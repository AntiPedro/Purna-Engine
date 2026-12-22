use mlua::{AnyUserData, Table};
use purna_physics::{Hit, Search, Volume};

type Params = Option<Table>;
fn options(lua: &Lua, params: Params) -> Result<Search> {
    let Some(t) = params else {
        return Ok(Search::default());
    };
    let mut search = Search {
        group: t.raw_get("CollisionGroup")?,
        include: match t.raw_get::<i32>("FilterType")? {
            0 => false,
            1 => true,
            _ => return Err(Error::runtime("invalid FilterType")),
        },
        respect_collide: t.raw_get("RespectCanCollide")?,
        limit: t.raw_get::<Option<usize>>("MaxParts")?.unwrap_or(0),
        ..Default::default()
    };
    let list: Table = t.raw_get("FilterDescendantsInstances")?;
    let mut pending = Vec::new();
    for item in list.sequence_values::<AnyUserData>() {
        pending.push(item?.borrow::<Object>()?.0);
    }
    let d = lua.app_data_ref::<DataModel>().unwrap();
    while let Some(id) = pending.pop() {
        if search.selected.insert(id) {
            pending.extend_from_slice(d.children(id));
        }
    }
    Ok(search)
}
fn block(center: L, size: Vector) -> Result<Volume> {
    match center {
        L::Vector(p) => Ok(Volume::Block(xyz(p), [0., 0., 0., 1.], xyz(size))),
        L::UserData(u) => {
            let f = u.borrow::<cframe::Frame>()?;
            Ok(Volume::Block(f.0.to_array(), f.1.to_array(), xyz(size)))
        }
        _ => Err(Error::runtime("expected CFrame")),
    }
}
fn cast(
    lua: &Lua,
    o: &Object,
    vol: Option<Volume>,
    origin: [f32; 3],
    dir: Vector,
    params: Params,
) -> Result<Option<Table>> {
    let opts = options(lua, params)?;
    let hit = spatial(lua, o, |w| match vol {
        Some(v) => w.cast(v, xyz(dir), &opts),
        None => w.search_ray(origin, xyz(dir), &opts),
    })?;
    let Some(Hit {
        position,
        normal,
        part,
        distance,
    }) = hit
    else {
        return Ok(None);
    };
    let table = lua.create_table()?;
    let [x, y, z] = position;
    table.set("Position", Vector::new(x, y, z))?;
    let [x, y, z] = normal;
    table.set("Normal", Vector::new(x, y, z))?;
    table.set("Instance", Object(part))?;
    table.set("Distance", distance)?;
    if let Some(Value::Enum(m)) = lua
        .app_data_ref::<DataModel>()
        .unwrap()
        .property(part, "Material")
    {
        table.set("Material", *m)?;
    }
    table.set_readonly(true);
    Ok(Some(table))
}
fn parts(lua: &Lua, o: &Object, v: Volume, p: Params) -> Result<Table> {
    let opts = options(lua, p)?;
    let ids = spatial(lua, o, |w| w.find_parts(v, &opts))?;
    lua.create_sequence_from(ids.into_iter().map(Object))
}
fn body<T>(
    lua: &Lua,
    o: &Object,
    f: impl FnOnce(&purna_physics::World, InstanceId) -> Option<T>,
) -> Result<T> {
    let d = lua.app_data_ref::<DataModel>().unwrap();
    let mut w = lua.app_data_mut::<purna_physics::World>().unwrap();
    w.refresh_queries(&d);
    f(&w, o.0).ok_or_else(|| Error::runtime("expected BasePart in Workspace"))
}
fn impulse(lua: &Lua, o: &Object, j: Vector, at: Option<Vector>, angular: bool) -> Result<()> {
    let mut d = lua.app_data_mut::<DataModel>().unwrap();
    let mut w = lua.app_data_mut::<purna_physics::World>().unwrap();
    w.impulse(&mut d, o.0, xyz(j), at.map(xyz), angular)
        .map_err(Error::runtime)
}
fn descendants(d: &DataModel, id: InstanceId, deep: bool) -> Vec<InstanceId> {
    let mut ids = d.children(id).to_vec();
    if deep {
        let mut i = 0;
        while i < ids.len() {
            ids.extend_from_slice(d.children(ids[i]));
            i += 1;
        }
    }
    ids
}
fn ancestors(d: &DataModel, id: InstanceId) -> impl Iterator<Item = InstanceId> + '_ {
    std::iter::successors(d.parent(id), |&p| d.parent(p))
}
fn is_a(d: &DataModel, id: InstanceId, base: &str) -> bool {
    d.class(id)
        .is_some_and(|c| c.name() == base || purna_core::schema::API.is_a(c.name(), base))
}
fn set_tag(lua: &Lua, o: &Object, key: String, on: bool) -> Result<()> {
    let mut d = lua.app_data_mut::<DataModel>().unwrap();
    if d.locked(o.0) {
        return Err(Error::runtime("read-only"));
    }
    let tags = d.tags(o.0).map_err(Error::external)?;
    if on && tags.len() >= 256 && !tags.contains(key.trim()) {
        return Err(Error::runtime("tag limit"));
    }
    d.set_tag(o.0, &key, on).map_err(Error::external)
}
fn attr(lua: &Lua, v: &Value) -> Result<L> {
    Ok(match v {
        Value::Bool(b) => L::Boolean(*b),
        Value::Number(n) => L::Number(*n),
        Value::Enum(n) => L::Number(*n as f64),
        Value::Text(s) => L::String(lua.create_string(s)?),
        Value::Vector3([x, y, z]) | Value::Color3([x, y, z]) => L::Vector(Vector::new(*x, *y, *z)),
    })
}
