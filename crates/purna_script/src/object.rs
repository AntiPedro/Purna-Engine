// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
impl UserData for Object {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("IsA", |lua, o, base: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            Ok(d.class(o.0)
                .is_some_and(|c| c.name() == base || purna_core::schema::API.is_a(c.name(), &base)))
        });
        m.add_method("GetPropertyChangedSignal", |lua, o, key: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            if d.class(o.0).is_none() || (key != "Name" && d.property(o.0, &key).is_none()) {
                return Err(Error::runtime(format!("{key} is not a valid property")));
            }
            drop(d);
            let signal: Function = lua.named_registry_value("property_signal")?;
            signal.call::<mlua::Table>((format!("{:?}", o.0), key))
        });
        m.add_method("GetPlayers", |lua, o, ()| {
            if lua.app_data_ref::<DataModel>().unwrap().class(o.0) != Some(C::Players) {
                return Err(Error::runtime("GetPlayers requires Players"));
            }
            let local: Option<mlua::Table> = lua.named_registry_value("local_player")?;
            lua.create_sequence_from(local)
        });
        m.add_method(
            "GetPlayerFromCharacter",
            |lua, o, obj: mlua::AnyUserData| {
                if lua.app_data_ref::<DataModel>().unwrap().class(o.0) != Some(C::Players) {
                    return Err(Error::runtime("GetPlayerFromCharacter requires Players"));
                }
                let local: Option<mlua::Table> = lua.named_registry_value("local_player")?;
                if let Some(player) = local {
                    let character = player.get::<mlua::AnyUserData>("Character")?;
                    if character.borrow::<Object>()?.0 == obj.borrow::<Object>()?.0 {
                        return Ok(Some(player));
                    }
                }
                Ok(None)
            },
        );
        m.add_method("Raycast", |lua, o, (origin, dir): (Vector, Vector)| {
            let Some(hit) = spatial(lua, o, |w| w.raycast(xyz(origin), xyz(dir)))? else {
                return Ok(None);
            };
            let table = lua.create_table()?;
            let [x, y, z] = hit.position;
            table.set("Position", Vector::new(x, y, z))?;
            let [x, y, z] = hit.normal;
            table.set("Normal", Vector::new(x, y, z))?;
            table.set("Instance", Object(hit.part))?;
            table.set("Distance", hit.distance)?;
            Ok(Some(table))
        });
        m.add_method("GetPartsInPart", |lua, o, part: mlua::AnyUserData| {
            let id = part.borrow::<Object>()?.0;
            let ids = spatial(lua, o, |w| w.overlapping(id))?;
            lua.create_sequence_from(ids.into_iter().map(Object))
        });
        m.add_method(
            "GetPartBoundsInBox",
            |lua, o, (center, size): (Vector, Vector)| {
                let ids = spatial(lua, o, |w| w.region(xyz(center), xyz(size)))?;
                lua.create_sequence_from(ids.into_iter().map(Object))
            },
        );
        m.add_method("GetService", |lua, o, k: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            if o.0 != d.root() {
                return Err(Error::runtime("GetService requires game"));
            }
            let extra: mlua::Table = lua.named_registry_value("services")?;
            if let Some(service) = extra.get::<Option<mlua::Table>>(k.as_str())? {
                return Ok(L::Table(service));
            }
            d.children(o.0)
                .iter()
                .find(|&&i| d.class(i).is_some_and(|c| c.name() == k))
                .copied()
                .ok_or_else(|| Error::runtime(format!("Unknown service: {k}")))
                .and_then(|id| lua.create_userdata(Object(id)).map(L::UserData))
        });
        m.add_method("FindFirstChild", |lua, o, k: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            Ok(d.children(o.0)
                .iter()
                .find(|&&id| d.name(id) == Some(&k))
                .copied()
                .map(Object))
        });
        m.add_method("Clone", |lua, o, ()| {
            let mut d = lua.app_data_mut::<DataModel>().unwrap();
            if d.locked(o.0) || d.len() + d.subtree_len(o.0) > purna_core::MAX_SCRIPT_INSTANCES {
                return Err(Error::runtime("cannot clone locked or oversized tree"));
            }
            d.clone_tree(o.0).map(Object).map_err(Error::external)
        });
        m.add_method("Destroy", |lua, o, ()| {
            let mut d = lua.app_data_mut::<DataModel>().unwrap();
            if d.protected_tree(o.0) {
                return Err(Error::runtime("read-only"));
            }
            d.destroy(o.0).map_err(Error::external)
        });
        m.add_method("GetChildren", |lua, o, ()| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            lua.create_sequence_from(d.children(o.0).iter().copied().map(Object))
        });
        m.add_meta_method(MetaMethod::Eq, |_, a, b: mlua::AnyUserData| {
            Ok(a.0 == b.borrow::<Object>()?.0)
        });
        m.add_meta_method(MetaMethod::Index, |lua, o, key: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            let id = o.0;
            if key == "WaitForChild" {
                return lua.named_registry_value("wait_for_child");
            }
            if d.class(id) == Some(C::Camera) && key == "CameraSubject" {
                return lua.named_registry_value(&format!("subject:{id:?}"));
            }
            if d.class(id) == Some(C::Humanoid) && matches!(key.as_str(), "Running" | "Jumping") {
                let signal: Function = lua.named_registry_value("humanoid_signal")?;
                drop(d);
                return signal.call((format!("{id:?}"), Object(id), key));
            }
            if key == "CFrame" {
                if let Some(f) = cframe::Frame::read(&d, id) {
                    return Ok(L::UserData(lua.create_userdata(f)?));
                }
            }
            if d.class(id) == Some(C::Players) && key == "LocalPlayer" {
                return lua.named_registry_value("local_player");
            }
            if id == d.root() {
                let extra: mlua::Table = lua.named_registry_value("services")?;
                if let Some(service) = extra.get::<Option<mlua::Table>>(key.as_str())? {
                    return Ok(L::Table(service));
                }
            }
            if matches!(key.as_str(), "Touched" | "TouchEnded")
                && matches!(d.class(id), Some(C::Part | C::MeshPart | C::SpawnLocation))
            {
                return Ok(L::UserData(lua.create_userdata(ContactSignal(
                    id,
                    if key == "Touched" {
                        EventKind::Start
                    } else {
                        EventKind::End
                    },
                ))?));
            }
            if key == "Died" && d.class(id) == Some(C::Humanoid) {
                return Ok(L::UserData(
                    lua.create_userdata(ContactSignal(id, EventKind::Died))?,
                ));
            }
            if key == "Name" {
                return Ok(L::String(
                    lua.create_string(d.name(id).unwrap_or_default())?,
                ));
            }
            if key == "ClassName" {
                return Ok(L::String(
                    lua.create_string(
                        d.class(id)
                            .ok_or_else(|| Error::runtime("removed instance"))?
                            .name(),
                    )?,
                ));
            }
            let child = if key == "Parent" {
                d.parent(id)
            } else {
                d.children(id)
                    .iter()
                    .find(|&&c| d.name(c) == Some(&key))
                    .copied()
            };
            if let Some(c) = child {
                return Ok(L::UserData(lua.create_userdata(Object(c))?));
            }
            Ok(match d.property(id, &key) {
                Some(Value::Bool(v)) => L::Boolean(*v),
                Some(Value::Number(v)) => L::Number(*v),
                Some(Value::Text(v)) => L::String(lua.create_string(v)?),
                Some(Value::Enum(v)) => L::Number(*v as f64),
                Some(Value::Vector3([x, y, z]) | Value::Color3([x, y, z])) => {
                    L::Vector(Vector::new(*x, *y, *z))
                }
                // Legacy games probe the single-part Player before falling back to the part itself.
                None if key == "Parent"
                    || (key == "HumanoidRootPart"
                        && d.class(id) == Some(C::Part)
                        && d.name(id) == Some("Player")) =>
                {
                    L::Nil
                }
                None => {
                    let class = d.class(id).map_or("Instance", C::name);
                    let name = d.name(id).unwrap_or_default();
                    return Err(Error::runtime(format!(
                        "{key} is not a valid member of {class} \"{name}\""
                    )));
                }
            })
        });
        m.add_meta_method(MetaMethod::NewIndex, |lua, o, (k, v): (String, L)| {
            let mut d = lua.app_data_mut::<DataModel>().unwrap();
            let id = o.0;
            if d.locked(id) || k == "Source" || k == "Locked" {
                return Err(Error::runtime("read-only"));
            }
            if k == "CameraSubject" && d.class(id) == Some(C::Camera) {
                if let L::UserData(ref object) = v {
                    object.borrow::<Object>()?;
                } else if !v.is_nil() {
                    return Err(Error::runtime("expected instance"));
                }
                return lua.set_named_registry_value(&format!("subject:{id:?}"), v);
            }
            if k == "Parent" {
                let L::UserData(parent) = v else {
                    return Err(Error::runtime("expected parent instance"));
                };
                let target = parent.borrow::<Object>()?.0;
                if d.locked(target) || d.protected_tree(id) {
                    return Err(Error::runtime("read-only"));
                }
                let mut cur = Some(target);
                for _ in 0..256 {
                    let Some(i) = cur else { break };
                    cur = d.parent(i);
                }
                if cur.is_some() {
                    return Err(Error::runtime("parent nesting limit"));
                }
                return d.reparent(id, target).map_err(Error::external);
            }
            let value = match v {
                L::UserData(f) if k == "CFrame" => {
                    return f.borrow::<cframe::Frame>()?.write(&mut d, id)
                }
                L::Boolean(b) => Value::Bool(b),
                L::Vector(t) if [t.x(), t.y(), t.z()].iter().all(|x| x.is_finite()) => {
                    let a = [t.x(), t.y(), t.z()];
                    if matches!(d.property(id, &k), Some(Value::Color3(_))) {
                        Value::Color3(a)
                    } else {
                        Value::Vector3(a)
                    }
                }
                L::String(s)
                    if matches!(k.as_str(), "Text" | "Target" | "CollisionGroup" | "Value")
                        && s.as_bytes().len() <= 4096 =>
                {
                    Value::Text(s.to_str()?.to_owned())
                }
                L::String(s) if k == "Name" && s.as_bytes().len() < 256 => {
                    let name = s.to_str()?;
                    if d.name(id) == Some(&name) {
                        return Ok(());
                    }
                    d.set_name(id, &name).map_err(Error::external)?;
                    drop(d);
                    return notify_property(lua, id, k);
                }
                L::Integer(n) if matches!(d.property(id, &k), Some(Value::Enum(_))) => {
                    Value::Enum(n as usize)
                }
                L::Integer(n) => Value::Number(n as f64),
                L::Number(n) if n.is_finite() => Value::Number(n),
                _ => return Err(Error::runtime("invalid property value")),
            };
            if d.property(id, &k) == Some(&value) {
                return Ok(());
            }
            d.set_property(id, &k, value).map_err(Error::external)?;
            drop(d);
            notify_property(lua, id, k)
        });
    }
}
