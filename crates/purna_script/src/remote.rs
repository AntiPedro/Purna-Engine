//! Values and packets that cross between the server and client VMs during Play.
use super::*;

/// A Luau value that can travel between VMs. Instances share one model, so they travel by handle.
#[derive(Clone, Debug, PartialEq)]
pub enum Wire {
    Nil,
    Bool(bool),
    Number(f64),
    Text(String),
    Vector([f32; 3]),
    Instance(InstanceId),
    /// The receiving VM's own local player.
    Player,
    Table(Vec<(Wire, Wire)>),
}

/// One message between the VMs: a remote event, an invoke and its reply, or a signal.
#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    pub op: String,
    pub target: String,
    pub id: String,
    pub key: String,
    pub req: u64,
    pub ok: bool,
    pub args: Vec<Wire>,
}

const MAX_DEPTH: usize = 8;
const MAX_ITEMS: usize = 512;

fn to_wire(lua: &Lua, value: &L, depth: usize) -> Wire {
    match value {
        L::Boolean(b) => Wire::Bool(*b),
        L::Integer(n) => Wire::Number(*n as f64),
        L::Number(n) => Wire::Number(*n),
        L::String(s) => Wire::Text(s.to_string_lossy()),
        L::Vector(v) => Wire::Vector([v.x(), v.y(), v.z()]),
        L::UserData(u) => u
            .borrow::<Object>()
            .map_or(Wire::Nil, |o| Wire::Instance(o.0)),
        L::Table(t) if depth < MAX_DEPTH => {
            let is_player = lua
                .named_registry_value::<Option<mlua::Table>>("local_player")
                .ok()
                .flatten()
                .is_some_and(|p| p == *t);
            if is_player {
                return Wire::Player;
            }
            let pairs = t
                .pairs::<L, L>()
                .take(MAX_ITEMS)
                .filter_map(|p| p.ok())
                .map(|(k, v)| (to_wire(lua, &k, depth + 1), to_wire(lua, &v, depth + 1)))
                .collect();
            Wire::Table(pairs)
        }
        _ => Wire::Nil,
    }
}

fn from_wire(lua: &Lua, wire: &Wire) -> Result<L> {
    Ok(match wire {
        Wire::Nil => L::Nil,
        Wire::Bool(b) => L::Boolean(*b),
        Wire::Number(n) => L::Number(*n),
        Wire::Text(s) => L::String(lua.create_string(s)?),
        Wire::Vector([x, y, z]) => L::Vector(Vector::new(*x, *y, *z)),
        Wire::Instance(id) => {
            let alive = lua
                .app_data_ref::<DataModel>()
                .is_some_and(|d| d.class(*id).is_some());
            if alive {
                L::UserData(lua.create_userdata(Object(*id))?)
            } else {
                L::Nil
            }
        }
        Wire::Player => lua
            .named_registry_value::<Option<mlua::Table>>("local_player")?
            .map_or(L::Nil, L::Table),
        Wire::Table(pairs) => {
            let t = lua.create_table()?;
            for (k, v) in pairs {
                let key = from_wire(lua, k)?;
                if !key.is_nil() {
                    t.set(key, from_wire(lua, v)?)?;
                }
            }
            L::Table(t)
        }
    })
}

fn packed(lua: &Lua, args: &[Wire]) -> Result<mlua::Table> {
    let t = lua.create_table()?;
    for (i, a) in args.iter().enumerate() {
        t.raw_set(i + 1, from_wire(lua, a)?)?;
    }
    t.set("n", args.len())?;
    Ok(t)
}

impl Packet {
    pub(super) fn from_lua(lua: &Lua, t: &mlua::Table) -> Result<Self> {
        let args: mlua::Table = t.get("args")?;
        let n: usize = args.get::<Option<usize>>("n")?.unwrap_or(0).min(MAX_ITEMS);
        let mut wires = Vec::with_capacity(n);
        for i in 1..=n {
            wires.push(to_wire(lua, &args.raw_get::<L>(i)?, 0));
        }
        Ok(Self {
            op: t.get("op")?,
            target: t.get::<Option<String>>("target")?.unwrap_or_default(),
            id: t.get::<Option<String>>("id")?.unwrap_or_default(),
            key: t.get::<Option<String>>("key")?.unwrap_or_default(),
            req: t.get::<Option<u64>>("req")?.unwrap_or(0),
            ok: t.get::<Option<bool>>("ok")?.unwrap_or(true),
            args: wires,
        })
    }

    pub(super) fn to_lua(&self, lua: &Lua) -> Result<mlua::Table> {
        let t = lua.create_table()?;
        t.set("op", self.op.as_str())?;
        t.set("target", self.target.as_str())?;
        t.set("id", self.id.as_str())?;
        t.set("key", self.key.as_str())?;
        t.set("req", self.req)?;
        t.set("ok", self.ok)?;
        t.set("args", packed(lua, &self.args)?)?;
        Ok(t)
    }
}

/// Every instance below the root whose class is `class`, in tree order.
pub(super) fn of_class(d: &DataModel, class: &str) -> Vec<InstanceId> {
    let mut found = vec![];
    let mut stack = vec![d.root()];
    while let Some(id) = stack.pop() {
        stack.extend(d.children(id).iter().rev());
        if d.class(id).is_some_and(|c| c.name() == class) {
            found.push(id);
        }
    }
    found
}
