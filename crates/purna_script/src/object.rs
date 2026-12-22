// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
include!("search.rs");
fn remote_class(lua: &Lua, o: &Object, class: C, method: &str) -> Result<()> {
    if lua.app_data_ref::<DataModel>().unwrap().class(o.0) != Some(class) {
        return Err(Error::runtime(format!(
            "{method} requires a {}",
            class.name()
        )));
    }
    Ok(())
}
impl UserData for Object {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("IsA", |lua, o, base: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            Ok(d.class(o.0)
                .is_some_and(|c| c.name() == base || purna_core::schema::API.is_a(c.name(), &base)))
        });
        m.add_method("GetPropertyChangedSignal", |lua, o, key: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            let virtual_value =
                key == "Value" && matches!(d.class(o.0), Some(C::ObjectValue | C::CFrameValue));
            if d.class(o.0).is_none()
                || (key != "Name" && !virtual_value && d.property(o.0, &key).is_none())
            {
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
        m.add_method(
            "Raycast",
            |lua, o, (origin, dir, p): (Vector, Vector, Params)| {
                cast(lua, o, None, xyz(origin), dir, p)
            },
        );
        m.add_method(
            "Spherecast",
            |lua, o, (pos, r, dir, p): (Vector, f32, Vector, Params)| {
                cast(lua, o, Some(Volume::Sphere(xyz(pos), r)), [0.; 3], dir, p)
            },
        );
        m.add_method(
            "Blockcast",
            |lua, o, (center, size, dir, p): (L, Vector, Vector, Params)| {
                cast(lua, o, Some(block(center, size)?), [0.; 3], dir, p)
            },
        );
        m.add_method(
            "Shapecast",
            |lua, o, (part, dir, p): (AnyUserData, Vector, Params)| {
                cast(
                    lua,
                    o,
                    Some(Volume::Part(part.borrow::<Object>()?.0)),
                    [0.; 3],
                    dir,
                    p,
                )
            },
        );
        m.add_method(
            "GetPartsInPart",
            |lua, o, (part, p): (AnyUserData, Params)| {
                parts(lua, o, Volume::Part(part.borrow::<Object>()?.0), p)
            },
        );
        m.add_method(
            "GetPartBoundsInBox",
            |lua, o, (center, size, p): (L, Vector, Params)| parts(lua, o, block(center, size)?, p),
        );
        m.add_method(
            "GetPartBoundsInRadius",
            |lua, o, (pos, r, p): (Vector, f32, Params)| {
                parts(lua, o, Volume::Sphere(xyz(pos), r), p)
            },
        );
        m.add_method("GetMass", |lua, o, ()| {
            body(lua, o, |w, id| w.part_mass(id))
        });
        m.add_method("GetVelocityAtPosition", |lua, o, point: Vector| {
            let [x, y, z] = body(lua, o, |w, id| w.point_velocity(id, xyz(point)))?;
            Ok(Vector::new(x, y, z))
        });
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
        m.add_method("ApplyImpulse", |lua, o, j: Vector| {
            impulse(lua, o, j, None, false)
        });
        m.add_method("ApplyAngularImpulse", |lua, o, j: Vector| {
            impulse(lua, o, j, None, true)
        });
        m.add_method(
            "ApplyImpulseAtPosition",
            |lua, o, (j, p): (Vector, Vector)| impulse(lua, o, j, Some(p), false),
        );
        m.add_method("GetDescendants", |lua, o, ()| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            lua.create_sequence_from(descendants(&d, o.0, true).into_iter().map(Object))
        });
        m.add_method(
            "FindFirstChild",
            |lua, o, (k, deep): (String, Option<bool>)| {
                let d = lua.app_data_ref::<DataModel>().unwrap();
                Ok(descendants(&d, o.0, deep.unwrap_or(false))
                    .into_iter()
                    .find(|&i| d.name(i) == Some(&k))
                    .map(Object))
            },
        );
        m.add_method("FindFirstChildOfClass", |lua, o, k: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            Ok(d.children(o.0)
                .iter()
                .copied()
                .find(|&i| d.class(i).is_some_and(|c| c.name() == k))
                .map(Object))
        });
        m.add_method(
            "FindFirstChildWhichIsA",
            |lua, o, (k, deep): (String, Option<bool>)| {
                let d = lua.app_data_ref::<DataModel>().unwrap();
                Ok(descendants(&d, o.0, deep.unwrap_or(false))
                    .into_iter()
                    .find(|&i| is_a(&d, i, &k))
                    .map(Object))
            },
        );
        m.add_method("FindFirstAncestor", |lua, o, k: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            let found = ancestors(&d, o.0).find(|&i| d.name(i) == Some(&k));
            Ok(found.map(Object))
        });
        m.add_method("FindFirstAncestorOfClass", |lua, o, k: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            let found = ancestors(&d, o.0).find(|&i| d.class(i).is_some_and(|c| c.name() == k));
            Ok(found.map(Object))
        });
        m.add_method("FindFirstAncestorWhichIsA", |lua, o, k: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            let found = ancestors(&d, o.0).find(|&i| is_a(&d, i, &k));
            Ok(found.map(Object))
        });
        m.add_function(
            "IsDescendantOf",
            |lua, (this, other): (AnyUserData, AnyUserData)| {
                let o = *this.borrow::<Object>()?;
                let d = lua.app_data_ref::<DataModel>().unwrap();
                let id = other.borrow::<Object>()?.0;
                let yes = ancestors(&d, o.0).any(|i| i == id);
                Ok(yes)
            },
        );
        m.add_function(
            "IsAncestorOf",
            |lua, (this, other): (AnyUserData, AnyUserData)| {
                let o = *this.borrow::<Object>()?;
                let d = lua.app_data_ref::<DataModel>().unwrap();
                let yes = ancestors(&d, other.borrow::<Object>()?.0).any(|i| i == o.0);
                Ok(yes)
            },
        );
        m.add_method("GetFullName", |lua, o, ()| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            let mut names: Vec<_> = std::iter::once(o.0)
                .chain(ancestors(&d, o.0))
                .take_while(|&i| i != d.root())
                .filter_map(|i| d.name(i))
                .collect();
            names.reverse();
            Ok(names.join("."))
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
        m.add_method("AddTag", |lua, o, key: String| set_tag(lua, o, key, true));
        m.add_method("RemoveTag", |lua, o, key: String| {
            set_tag(lua, o, key, false)
        });
        m.add_method("HasTag", |lua, o, key: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            Ok(d.tags(o.0).map_err(Error::external)?.contains(key.trim()))
        });
        m.add_method("GetTags", |lua, o, ()| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            lua.create_sequence_from(d.tags(o.0).map_err(Error::external)?.iter().cloned())
        });
        m.add_method("GetAttributes", |lua, o, ()| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            let t = lua.create_table()?;
            for (k, v) in d.attributes(o.0).map_err(Error::external)? {
                t.set(k.as_str(), attr(lua, v)?)?;
            }
            Ok(t)
        });
        m.add_method("GetAttribute", |lua, o, key: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            d.attributes(o.0)
                .map_err(Error::external)?
                .get(key.trim())
                .map(|v| attr(lua, v))
                .transpose()
        });
        m.add_method("SetAttribute", |lua, o, (key, value): (String, L)| {
            let mut d = lua.app_data_mut::<DataModel>().unwrap();
            if d.locked(o.0) || key.trim().starts_with("RBX") {
                return Err(Error::runtime("read-only"));
            }
            let values = d.attributes(o.0).map_err(Error::external)?;
            if values.len() >= 256 && !values.contains_key(key.trim()) {
                return Err(Error::runtime("attribute limit"));
            }
            let next = match value {
                L::Nil => None,
                L::Boolean(b) => Some(Value::Bool(b)),
                L::Integer(n) => Some(Value::Number(n as f64)),
                L::Number(n) if n.is_finite() => Some(Value::Number(n)),
                L::String(s) if s.as_bytes().len() <= 4096 => {
                    Some(Value::Text(s.to_str()?.to_owned()))
                }
                L::Vector(v) if xyz(v).into_iter().all(f32::is_finite) => {
                    Some(Value::Vector3(xyz(v)))
                }
                _ => return Err(Error::runtime("unsupported attribute")),
            };
            d.set_attribute(o.0, &key, next).map_err(Error::external)
        });
        m.add_method("Fire", |lua, o, args: MultiValue| {
            let class = lua.app_data_ref::<DataModel>().unwrap().class(o.0);
            if class != Some(C::BindableEvent) {
                return Err(Error::runtime("Fire requires a BindableEvent"));
            }
            hook(lua, "fire")?.call::<()>((format!("{:?}", o.0), args))
        });
        m.add_method("Invoke", |lua, o, args: MultiValue| {
            let class = lua.app_data_ref::<DataModel>().unwrap().class(o.0);
            if class != Some(C::BindableFunction) {
                return Err(Error::runtime("Invoke requires a BindableFunction"));
            }
            hook(lua, "invoke")?.call::<MultiValue>((format!("{:?}", o.0), args))
        });
        m.add_method("FireServer", |lua, o, args: MultiValue| {
            remote_class(lua, o, C::RemoteEvent, "FireServer")?;
            let player: Option<mlua::Table> = lua.named_registry_value("local_player")?;
            hook(lua, "remoteSend")?.call::<()>((format!("{:?}", o.0), "server", player, args))
        });
        m.add_method("FireClient", |lua, o, (player, args): (L, MultiValue)| {
            remote_class(lua, o, C::RemoteEvent, "FireClient")?;
            if !matches!(player, L::Table(_)) {
                return Err(Error::runtime("FireClient expects a Player"));
            }
            hook(lua, "remoteSend")?.call::<()>((format!("{:?}", o.0), "client", args))
        });
        m.add_method("FireAllClients", |lua, o, args: MultiValue| {
            remote_class(lua, o, C::RemoteEvent, "FireAllClients")?;
            hook(lua, "remoteSend")?.call::<()>((format!("{:?}", o.0), "client", args))
        });
        m.add_method("InputHoldBegin", |lua, o, ()| {
            remote_class(lua, o, C::ProximityPrompt, "InputHoldBegin")?;
            let player: Option<mlua::Table> = lua.named_registry_value("local_player")?;
            hook(lua, "holdBegin")?.call::<()>((format!("{:?}", o.0), Object(o.0), player))
        });
        m.add_method("InputHoldEnd", |lua, o, ()| {
            remote_class(lua, o, C::ProximityPrompt, "InputHoldEnd")?;
            let player: Option<mlua::Table> = lua.named_registry_value("local_player")?;
            hook(lua, "holdEnd")?.call::<()>((format!("{:?}", o.0), player))
        });
        m.add_method("GetChildren", |lua, o, ()| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            lua.create_sequence_from(d.children(o.0).iter().copied().map(Object))
        });
        // A function, not a method: comparing an instance with itself would
        // otherwise borrow the same userdata twice.
        m.add_meta_function(
            MetaMethod::Eq,
            |_, (a, b): (mlua::AnyUserData, mlua::AnyUserData)| {
                let left = a.borrow::<Object>()?.0;
                let right = b.borrow::<Object>()?.0;
                Ok(left == right)
            },
        );
        m.add_meta_method(MetaMethod::Index, |lua, o, key: String| {
            let d = lua.app_data_ref::<DataModel>().unwrap();
            let id = o.0;
            if key == "WaitForChild" {
                return lua.named_registry_value("wait_for_child");
            }
            match (d.class(id), key.as_str()) {
                (Some(C::BindableEvent), "Event") => {
                    drop(d);
                    return hook(lua, "event")?.call::<L>(format!("{id:?}"));
                }
                (Some(C::BindableFunction), "OnInvoke") => {
                    drop(d);
                    return hook(lua, "getInvoke")?.call::<L>(format!("{id:?}"));
                }
                // Yielding needs a Luau frame, so these return a closure instead of a Rust method.
                (Some(C::RemoteFunction), "InvokeServer" | "InvokeClient") => {
                    drop(d);
                    let side = if key == "InvokeServer" {
                        "server"
                    } else {
                        "client"
                    };
                    return hook(lua, "remoteInvokeFn")?.call::<L>((format!("{id:?}"), side));
                }
                (Some(C::RemoteEvent), "OnServerEvent" | "OnClientEvent") => {
                    drop(d);
                    let side = if key == "OnServerEvent" {
                        "server"
                    } else {
                        "client"
                    };
                    return hook(lua, "remoteEvent")?.call::<L>((format!("{id:?}"), side));
                }
                (Some(C::RemoteFunction), "OnServerInvoke" | "OnClientInvoke") => {
                    drop(d);
                    let side = if key == "OnServerInvoke" {
                        "server"
                    } else {
                        "client"
                    };
                    return hook(lua, "getRemoteInvoke")?.call::<L>((format!("{id:?}"), side));
                }
                (
                    Some(C::ClickDetector),
                    "MouseClick" | "RightMouseClick" | "MouseHoverEnter" | "MouseHoverLeave",
                )
                | (
                    Some(C::ProximityPrompt),
                    "Triggered"
                    | "TriggerEnded"
                    | "PromptShown"
                    | "PromptHidden"
                    | "PromptButtonHoldBegan"
                    | "PromptButtonHoldEnded",
                ) => {
                    drop(d);
                    return hook(lua, "objectSignal")?.call::<L>((format!("{id:?}"), key));
                }
                (Some(C::WeldConstraint | C::Weld), "Part0" | "Part1")
                | (Some(C::Beam | C::Trail), "Attachment0" | "Attachment1")
                | (Some(C::BillboardGui | C::SurfaceGui), "Adornee")
                | (Some(C::Sound), "SoundGroup") => {
                    return Ok(match d.property(id, &key) {
                        Some(Value::Text(path)) => {
                            d.resolve_path(path).map_or(Ok(L::Nil), |t| {
                                lua.create_userdata(Object(t)).map(L::UserData)
                            })?
                        }
                        _ => L::Nil,
                    });
                }
                (Some(c), "Changed") if c.is_value_object() => {
                    drop(d);
                    return hook(lua, "changed")?.call::<L>((format!("{id:?}"), Object(id)));
                }
                (Some(C::ObjectValue), "Value") => {
                    let held: L = lua.named_registry_value(&format!("value:{id:?}"))?;
                    // A destroyed target reads as nil, like Roblox.
                    if let L::UserData(u) = &held {
                        if u.borrow::<Object>().is_ok_and(|t| d.class(t.0).is_none()) {
                            return Ok(L::Nil);
                        }
                    }
                    return Ok(held);
                }
                (Some(C::CFrameValue), "Value") => {
                    let held: L = lua.named_registry_value(&format!("value:{id:?}"))?;
                    if held.is_nil() {
                        let identity = cframe::Frame(glam::Vec3::ZERO, glam::Quat::IDENTITY);
                        return Ok(L::UserData(lua.create_userdata(identity)?));
                    }
                    return Ok(held);
                }
                _ => {}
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
                && d.class(id).is_some_and(C::is_base_part)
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
                    // Gameplay members (Tool.Equipped, Seat.Occupant, Humanoid:EquipTool ...) live in
                    // the Luau service layer, which sees the same scene through `Object`.
                    if matches!(
                        class,
                        "Tool"
                            | "Seat"
                            | "VehicleSeat"
                            | "Accessory"
                            | "Humanoid"
                            | "Sound"
                            | "Animator"
                            | "AnimationController"
                            | "ParticleEmitter"
                            | "Trail"
                            | "TextBox"
                            | "ImageButton"
                            | "TextButton"
                    ) {
                        drop(d);
                        let found: Option<mlua::Table> = hook(lua, "member")?.call((
                            format!("{id:?}"),
                            Object(id),
                            class,
                            key.as_str(),
                        ))?;
                        if let Some(found) = found {
                            return found.get::<L>(1);
                        }
                        let d = lua.app_data_ref::<DataModel>().unwrap();
                        let name = d.name(id).unwrap_or_default();
                        return Err(Error::runtime(format!(
                            "{key} is not a valid member of {class} \"{name}\""
                        )));
                    }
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
            match (d.class(id), k.as_str()) {
                (Some(C::BindableFunction), "OnInvoke") => {
                    if !matches!(v, L::Function(_) | L::Nil) {
                        return Err(Error::runtime("OnInvoke expects a function"));
                    }
                    drop(d);
                    return hook(lua, "setInvoke")?.call::<()>((format!("{id:?}"), v));
                }
                (Some(C::RemoteFunction), "OnServerInvoke" | "OnClientInvoke") => {
                    if !matches!(v, L::Function(_) | L::Nil) {
                        return Err(Error::runtime(format!("{k} expects a function")));
                    }
                    drop(d);
                    let side = if k == "OnServerInvoke" {
                        "server"
                    } else {
                        "client"
                    };
                    return hook(lua, "setRemoteInvoke")?.call::<()>((format!("{id:?}"), side, v));
                }
                (Some(C::WeldConstraint | C::Weld), "Part0" | "Part1") => {
                    let path = match &v {
                        L::Nil => String::new(),
                        L::UserData(u) => {
                            let target = u.borrow::<Object>()?.0;
                            if !d.class(target).is_some_and(C::is_base_part) {
                                return Err(Error::runtime(format!("{k} expects a BasePart")));
                            }
                            d.path_of(target)
                                .ok_or_else(|| Error::runtime("removed instance"))?
                        }
                        _ => return Err(Error::runtime(format!("{k} expects a BasePart or nil"))),
                    };
                    d.set_property(id, &k, Value::Text(path))
                        .map_err(Error::external)?;
                    drop(d);
                    return notify_property(lua, id, k);
                }
                (Some(C::Beam | C::Trail), "Attachment0" | "Attachment1") => {
                    let path = match &v {
                        L::Nil => String::new(),
                        L::UserData(u) => {
                            let target = u.borrow::<Object>()?.0;
                            if d.class(target) != Some(C::Attachment) {
                                return Err(Error::runtime(format!("{k} expects an Attachment")));
                            }
                            d.path_of(target)
                                .ok_or_else(|| Error::runtime("removed instance"))?
                        }
                        _ => return Err(Error::runtime(format!("{k} expects an Attachment or nil"))),
                    };
                    d.set_property(id, &k, Value::Text(path))
                        .map_err(Error::external)?;
                    drop(d);
                    return notify_property(lua, id, k);
                }
                (Some(C::BillboardGui | C::SurfaceGui), "Adornee") => {
                    let path = match &v {
                        L::Nil => String::new(),
                        L::UserData(u) => {
                            let target = u.borrow::<Object>()?.0;
                            d.path_of(target)
                                .ok_or_else(|| Error::runtime("removed instance"))?
                        }
                        _ => return Err(Error::runtime("Adornee expects an Instance or nil")),
                    };
                    d.set_property(id, &k, Value::Text(path))
                        .map_err(Error::external)?;
                    drop(d);
                    return notify_property(lua, id, k);
                }
                (Some(C::Sound), "SoundGroup") => {
                    let path = match &v {
                        L::Nil => String::new(),
                        L::UserData(u) => {
                            let target = u.borrow::<Object>()?.0;
                            if d.class(target) != Some(C::SoundGroup) {
                                return Err(Error::runtime("SoundGroup expects a SoundGroup"));
                            }
                            d.path_of(target)
                                .ok_or_else(|| Error::runtime("removed instance"))?
                        }
                        _ => return Err(Error::runtime("SoundGroup expects a SoundGroup or nil")),
                    };
                    d.set_property(id, &k, Value::Text(path))
                        .map_err(Error::external)?;
                    drop(d);
                    return notify_property(lua, id, k);
                }
                (Some(C::ObjectValue), "Value") => {
                    match &v {
                        L::UserData(u) => drop(u.borrow::<Object>()?),
                        L::Nil => {}
                        _ => return Err(Error::runtime("expected Instance or nil")),
                    }
                    drop(d);
                    lua.set_named_registry_value(&format!("value:{id:?}"), v)?;
                    return notify_property(lua, id, k);
                }
                (Some(C::CFrameValue), "Value") => {
                    match &v {
                        L::UserData(u) => drop(u.borrow::<cframe::Frame>()?),
                        _ => return Err(Error::runtime("expected CFrame")),
                    }
                    drop(d);
                    lua.set_named_registry_value(&format!("value:{id:?}"), v)?;
                    return notify_property(lua, id, k);
                }
                _ => {}
            }
            let v = match v {
                // IntValue stores whole numbers only.
                L::Number(n)
                    if k == "Value" && d.class(id) == Some(C::IntValue) && n.is_finite() =>
                {
                    L::Number(n.round())
                }
                other => other,
            };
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
