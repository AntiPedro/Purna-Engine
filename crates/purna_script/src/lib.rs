// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Session-local Luau VM. Scene ownership is lent to the VM only during calls.
mod cframe;
mod error_text;
mod number_format;
mod services;
use mlua::{
    Error, Function, Lua, MetaMethod, MultiValue, Result, UserData, UserDataMethods, Value as L,
    Vector,
};
use purna_core::{ClassName as C, DataModel, InstanceId, Value};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
pub enum Message {
    Print(String),
    Warn(String),
    Error(String),
}
#[derive(Clone, Copy)]
struct Object(InstanceId);
fn spatial<T>(lua: &Lua, object: &Object, f: impl FnOnce(&purna_physics::World) -> T) -> Result<T> {
    let d = lua.app_data_ref::<DataModel>().unwrap();
    if object.0 != d.service(C::Workspace) {
        return Err(Error::runtime("Expected Workspace"));
    }
    let mut scene = lua.app_data_mut::<purna_physics::World>().unwrap();
    scene.refresh_queries(&d);
    Ok(f(&scene))
}
fn xyz(v: Vector) -> [f32; 3] {
    [v.x(), v.y(), v.z()]
}
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
#[derive(Clone)]
struct Connection(Arc<AtomicBool>);
impl Connection {
    fn active(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    fn stop(&self) {
        self.0.store(false, Ordering::Relaxed)
    }
}
impl UserData for Connection {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("Disconnect", |_, c, ()| {
            c.stop();
            Ok(())
        });
    }
}
#[derive(Clone, Copy, PartialEq)]
struct ContactSignal(InstanceId, EventKind);
#[derive(Clone, Copy, PartialEq)]
enum EventKind {
    Start,
    End,
    Died,
}
#[derive(Clone)]
struct Listener {
    signal: ContactSignal,
    connection: Connection,
    once: bool,
    callback: Function,
}
impl UserData for ContactSignal {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        for (method, once) in [("Connect", false), ("Once", true)] {
            m.add_method(method, move |lua, signal, callback: Function| {
                let mut list = lua.app_data_mut::<Vec<Listener>>().unwrap();
                list.retain(|l| l.connection.active());
                if list.len() >= 1024 {
                    return Err(Error::runtime("contact listener limit"));
                }
                let connection = Connection(Arc::new(AtomicBool::new(true)));
                list.push(Listener {
                    signal: *signal,
                    connection: connection.clone(),
                    once,
                    callback,
                });
                Ok(connection)
            });
        }
    }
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
            if d.len() > 5000 || d.locked(o.0) {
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

fn notify_property(lua: &Lua, id: InstanceId, key: String) -> Result<()> {
    let notify: Function = lua.named_registry_value("property_changed")?;
    notify.call((format!("{id:?}"), key))
}
fn environment(
    lua: &Lua,
    root: InstanceId,
    ws: InstanceId,
    id: Option<InstanceId>,
) -> Result<mlua::Table> {
    let env = lua.create_table()?;
    let mt = lua.create_table()?;
    mt.set("__index", lua.globals())?;
    env.set_metatable(Some(mt))?;
    env.set("game", Object(root))?;
    env.set("workspace", Object(ws))?;
    env.set("script", id.map(Object))?;
    Ok(env)
}

fn require(lua: &Lua, object: mlua::AnyUserData) -> Result<L> {
    let id = object.borrow::<Object>()?.0;
    let (name, source, root, ws) = {
        let d = lua.app_data_ref::<DataModel>().unwrap();
        if d.class(id) != Some(C::ModuleScript) {
            return Err(Error::runtime("require expects ModuleScript"));
        }
        let Some(Value::Text(src)) = d.property(id, "Source") else {
            return Err(Error::runtime("missing module source"));
        };
        (
            d.name(id).unwrap_or("ModuleScript").to_owned(),
            src.clone(),
            d.root(),
            d.service(C::Workspace),
        )
    };
    let key = format!("module:{id:?}");
    let cached: L = lua.named_registry_value(&key)?;
    if !cached.is_nil() {
        return Ok(cached);
    }
    let busy = format!("loading:{id:?}");
    if lua.named_registry_value::<Option<bool>>(&busy)?.is_some() {
        return Err(Error::runtime("circular require"));
    }
    let env = environment(lua, root, ws, Some(id))?;
    lua.set_named_registry_value(&busy, true)?;
    let result = lua
        .load(source)
        .set_name(name)
        .set_environment(env)
        .eval::<L>();
    lua.unset_named_registry_value(&busy)?;
    let value = result?;
    if value.is_nil() {
        return Err(Error::runtime("module must return a value"));
    }
    lua.set_named_registry_value(&key, value.clone())?;
    Ok(value)
}

pub struct Runtime {
    pub started: usize,
    advance: Function,
    lua: Lua,
    updates: Vec<(String, Function)>,
}
impl Runtime {
    pub fn new() -> Result<Self> {
        // Load metadata before installing any script execution deadline.
        std::sync::LazyLock::force(&purna_core::schema::API);
        let lua = Lua::new();
        lua.set_memory_limit(32 * 1024 * 1024)?;
        lua.set_app_data(DataModel::new());
        lua.set_app_data(purna_physics::World::default());
        lua.set_app_data(Vec::<Message>::new());
        lua.set_app_data(Vec::<Listener>::new());
        lua.set_interrupt(|l| {
            if l.app_data_ref::<Instant>()
                .is_some_and(|t| Instant::now() > *t)
            {
                Err(Error::runtime("execution time exceeded"))
            } else {
                Ok(mlua::VmState::Continue)
            }
        });
        for key in ["print", "warn", "reportTaskError"] {
            lua.globals().set(
                key,
                lua.create_function(move |l, args: MultiValue| {
                    if l.app_data_ref::<Vec<Message>>().unwrap().len() >= 256 {
                        return Ok(());
                    }
                    let mut text = String::new();
                    for arg in args.into_iter().take(32) {
                        if !text.is_empty() {
                            text.push('\t')
                        }
                        if let L::Vector(v) = arg {
                            text.push_str(
                                &[v.x(), v.y(), v.z()]
                                    .map(number_format::component)
                                    .join(", "),
                            );
                        } else {
                            text.extend(arg.to_string()?.chars().take(1024));
                        }
                        if text.len() > 4096 {
                            break;
                        }
                    }
                    l.app_data_mut::<Vec<Message>>()
                        .unwrap()
                        .push(if key == "reportTaskError" {
                            Message::Error(text)
                        } else if key == "warn" {
                            Message::Warn(text)
                        } else {
                            Message::Print(text)
                        });
                    Ok(())
                })?,
            )?;
        }
        let instance = lua.create_table()?;
        instance.set(
            "new",
            lua.create_function(|l, (kind, parent): (String, Option<mlua::AnyUserData>)| {
                let mut d = l.app_data_mut::<DataModel>().unwrap();
                let class = if kind == "Player" {
                    C::Player
                } else {
                    C::INSERTABLE
                        .iter()
                        .copied()
                        .find(|c| {
                            c.name() == kind
                                && !matches!(c, C::Script | C::LocalScript | C::ModuleScript)
                                && purna_core::schema::support(c.name())
                                    != purna_core::schema::Support::Placeholder
                        })
                        .ok_or_else(|| {
                            Error::runtime(format!(
                                "Unable to create an Instance of type \"{kind}\""
                            ))
                        })?
                };
                let parent = match parent {
                    Some(p) => p.borrow::<Object>()?.0,
                    None => d.service(if class == C::ScreenGui {
                        C::StarterGui
                    } else {
                        C::Workspace
                    }),
                };
                if d.locked(parent) || d.len() >= 10000 {
                    return Err(Error::runtime("Locked parent or instance limit"));
                }
                let mut cursor = Some(parent);
                let mut depth = 0;
                while let Some(p) = cursor {
                    depth += 1;
                    if depth > 256 {
                        return Err(Error::runtime("Hierarchy limit"));
                    }
                    cursor = d.parent(p);
                }
                let id = d.create(class, parent).map_err(Error::external)?;
                d.place_new(id);
                Ok(Object(id))
            })?,
        )?;
        lua.globals().set("Instance", instance)?;
        // Local numeric IDs deliberately match serialized Purna values, not dump ordinals.
        let enums = lua.create_table()?;
        let materials = lua.create_table()?;
        for (i, name) in purna_core::MATERIALS.iter().enumerate() {
            materials.set(*name, i)?;
        }
        materials.set_readonly(true);
        enums.set("Material", materials)?;
        enums.set_readonly(true);
        lua.globals().set("Enum", enums)?;
        cframe::install(&lua)?;
        let (extra, advance, wait, signal, properties, changed): (
            mlua::Table,
            Function,
            Function,
            Function,
            Function,
            Function,
        ) = lua.load(services::BOOT).set_name("PurnaServices").eval()?;
        lua.set_named_registry_value("property_signal", properties)?;
        lua.set_named_registry_value("property_changed", changed)?;
        lua.set_named_registry_value("wait_for_child", wait)?;
        lua.set_named_registry_value("humanoid_signal", signal)?;
        lua.set_named_registry_value("services", extra)?;
        lua.globals()
            .set("require", lua.create_function(require)?)?;
        lua.sandbox(true)?;
        Ok(Self {
            lua,
            advance,
            started: 0,
            updates: vec![],
        })
    }
    pub fn set_character(&mut self, id: InstanceId) -> Result<()> {
        let player = self.lua.create_table()?;
        player.set("Name", "Player")?;
        player.set("UserId", 1)?;
        player.set("Character", Object(id))?;
        player.set_readonly(true);
        self.lua.set_named_registry_value("local_player", player)
    }
    fn budget(&self) {
        self.lua
            .set_app_data(Instant::now() + Duration::from_millis(30));
    }
    fn enter(&self, d: &mut DataModel) {
        std::mem::swap(&mut *self.lua.app_data_mut::<DataModel>().unwrap(), d);
        self.budget()
    }
    fn leave(&self, d: &mut DataModel) -> Vec<Message> {
        std::mem::swap(&mut *self.lua.app_data_mut::<DataModel>().unwrap(), d);
        std::mem::take(&mut *self.lua.app_data_mut::<Vec<Message>>().unwrap())
    }
    pub fn run(&mut self, d: &mut DataModel, id: Option<InstanceId>, source: &str) -> Vec<Message> {
        let name = id
            .and_then(|i| d.name(i))
            .unwrap_or("CommandBar")
            .to_owned();
        let root = d.root();
        let ws = d.service(C::Workspace);
        self.enter(d);
        let result = (|| -> Result<L> {
            let env = environment(&self.lua, root, ws, id)?;
            let f = self
                .lua
                .load(source)
                .set_name(&name)
                .set_environment(env)
                .into_function()?;
            self.lua.create_thread(f)?.resume(())
        })();
        let mut logs = self.leave(d);
        if result.is_ok() && id.is_some() {
            self.started += 1;
        }
        match result {
            Ok(L::Function(f)) => self.updates.push((name, f)),
            Err(e) => logs.push(Message::Error(format!(
                "{name}: {}",
                error_text::roblox_message(&e)
            ))),
            _ => {}
        }
        logs
    }
    pub fn input(&self, keys: &[&str], delta: [f32; 2]) -> Result<()> {
        let services: mlua::Table = self.lua.named_registry_value("services")?;
        let input: mlua::Table = services.get("UserInputService")?;
        let held = self.lua.create_table()?;
        for &k in keys {
            held.set(k, true)?;
        }
        input.set("keys", held)?;
        input.set("delta", Vector::new(delta[0], delta[1], 0.))
    }
    pub fn start_player(
        &mut self,
        d: &mut DataModel,
        spawn: Option<[f32; 3]>,
    ) -> (Option<InstanceId>, Vec<Message>) {
        let mut logs = vec![];
        let snapshot = d.clone();
        let result = (|| -> Result<InstanceId> {
            let root = d.root();
            let ws = d.service(C::Workspace);
            self.enter(d);
            let result = (|| -> Result<InstanceId> {
                let env = environment(&self.lua, root, ws, None)?;
                let boot = self.lua
                    .load("return require(game.StarterPlayer.StarterPlayerScripts.PlayersService)(...)")
                    .set_environment(env).set_name("PlayerBootstrap").into_function()?;
                let body: mlua::AnyUserData =
                    boot.call(spawn.map(|[x, y, z]| Vector::new(x, y, z)))?;
                let id = body.borrow::<Object>()?.0;
                Ok(id)
            })();
            logs.extend(self.leave(d));
            let body = result?;
            if d.class(body) != Some(C::Model)
                || d.child(body, "HumanoidRootPart").and_then(|i| d.class(i)) != Some(C::Part)
                || d.child(body, "Humanoid").and_then(|i| d.class(i)) != Some(C::Humanoid)
            {
                return Err(Error::runtime(
                    "Avatar needs a Model, HumanoidRootPart and Humanoid",
                ));
            }
            self.set_character(body)?;
            let player = d
                .child(d.service(C::Players), "Player")
                .ok_or_else(|| Error::runtime("PlayersService did not create a player"))?;
            let local: mlua::Table = self.lua.named_registry_value("local_player")?;
            local.set_readonly(false);
            local.set("PlayerScripts", Object(player))?;
            local.set_readonly(true);
            logs.extend(self.run(d, None, "require(game.Players.Player.PlayerModule)"));
            logs.extend(self.start_in(
                d,
                C::LocalScript,
                vec![
                    d.service(C::Workspace),
                    player,
                    d.service(C::StarterGui),
                    d.service(C::ServerScriptService),
                    d.service(C::ReplicatedFirst),
                    d.service(C::StarterPack),
                ],
            ));
            Ok(body)
        })();
        match result {
            Ok(i) => (Some(i), logs),
            Err(e) => {
                *d = snapshot;
                let _ = self.lua.unset_named_registry_value("local_player");
                logs.push(Message::Error(error_text::roblox_message(&e)));
                (None, logs)
            }
        }
    }
    pub fn start(&mut self, d: &mut DataModel) -> Vec<Message> {
        self.start_in(
            d,
            C::Script,
            vec![d.service(C::Workspace), d.service(C::ServerScriptService)],
        )
    }
    fn start_in(
        &mut self,
        d: &mut DataModel,
        class: C,
        mut stack: Vec<InstanceId>,
    ) -> Vec<Message> {
        let mut logs = vec![];
        while let Some(id) = stack.pop() {
            stack.extend(d.children(id).iter().rev());
            let context = match (d.class(id), d.property(id, "RunContext")) {
                (Some(C::Script | C::LocalScript), Some(Value::Enum(1))) => Some(C::Script),
                (Some(C::Script | C::LocalScript), Some(Value::Enum(2))) => Some(C::LocalScript),
                (actual, _) => actual,
            };
            if context == Some(class) && d.property(id, "Disabled") != Some(&Value::Bool(true)) {
                if let Some(Value::Text(src)) = d.property(id, "Source").cloned() {
                    logs.extend(self.run(d, Some(id), &src));
                }
            }
        }
        logs
    }
    pub fn contacts(&mut self, d: &mut DataModel, events: &[purna_physics::Touch]) -> Vec<Message> {
        use purna_physics::Touch;
        if events.is_empty() {
            return vec![];
        }
        let listeners = {
            let mut list = self.lua.app_data_mut::<Vec<Listener>>().unwrap();
            list.retain(|l| l.connection.active() && d.class(l.signal.0).is_some());
            list.clone()
        };
        if listeners.is_empty() {
            return vec![];
        }
        self.enter(d);
        let mut errors = vec![];
        'batch: for event in events {
            let ((a, b), start) = match *event {
                Touch::Touched(pair) => (pair, EventKind::Start),
                Touch::TouchEnded(pair) => (pair, EventKind::End),
                Touch::Died(id) => ((id, id), EventKind::Died),
            };
            for (id, other) in [(a, b), (b, a)]
                .into_iter()
                .take(if a == b { 1 } else { 2 })
            {
                for l in listeners
                    .iter()
                    .filter(|l| l.signal == ContactSignal(id, start) && l.connection.active())
                {
                    if Instant::now() > *self.lua.app_data_ref::<Instant>().unwrap() {
                        errors.push(Message::Error("contact callback budget exceeded".into()));
                        break 'batch;
                    }
                    if l.once {
                        l.connection.stop();
                    }
                    let result = if start == EventKind::Died {
                        l.callback.call::<()>(())
                    } else {
                        l.callback.call::<()>(Object(other))
                    };
                    if let Err(e) = result {
                        l.connection.stop();
                        errors.push(Message::Error(format!(
                            "contact: {}",
                            error_text::roblox_message(&e)
                        )));
                    }
                }
            }
        }
        let mut logs = self.leave(d);
        logs.extend(errors);
        logs
    }
    pub fn tick(&mut self, d: &mut DataModel, dt: f32) -> Vec<Message> {
        if !dt.is_finite() || dt < 0. {
            return vec![Message::Error("invalid frame time".into())];
        }
        self.enter(d);
        let mut errors = vec![];
        if let Err(e) = self.advance.call::<()>(dt) {
            errors.push(Message::Error(error_text::roblox_message(&e)));
        }
        self.updates.retain(|(name, f)| match f.call::<()>(dt) {
            Ok(_) => true,
            Err(e) => {
                errors.push(Message::Error(format!(
                    "{name}: {}",
                    error_text::roblox_message(&e)
                )));
                false
            }
        });
        let mut logs = self.leave(d);
        logs.extend(errors);
        logs
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_luau_and_update() {
        let mut vm = Runtime::new().unwrap();
        let mut d = DataModel::new();
        let out=vm.run(&mut d,None,"local n: number = 4; n += 1; print(n); return function(dt) workspace.Baseplate.Position = Vector3.new(dt,2,3) end");
        assert_eq!(out, vec![Message::Print("5".into())]);
        assert!(vm.tick(&mut d, 0.5).is_empty());
        let id = d.children(d.service(C::Workspace))[3];
        assert_eq!(
            d.property(id, "Position"),
            Some(&Value::Vector3([0.5, 2., 3.]))
        );
    }
    #[test]
    fn interrupts_loop() {
        let mut vm = Runtime::new().unwrap();
        assert!(matches!(
            vm.run(&mut DataModel::new(), None, "while true do end")
                .first(),
            Some(Message::Error(_))
        ));
    }
}

#[test]
fn examples_respond_to_player() {
    for (index, pos, expected) in [
        (0, [0., 12.5, -60.], "Finish"),
        (1, [-5., 2., -7.], "1 / 5"),
        (2, [-8., 2., -8.], "Gate open"),
        (3, [-6., 2., -8.], "2 / 4"),
        (4, [0., 2., -26.], "Safe!"),
        (5, [0., 2., -10.], "1 / 4"),
    ] {
        let mut d = purna_core::games::example(index).unwrap();
        let id = d.create(C::Part, d.service(C::Workspace)).unwrap();
        d.set_name(id, "Player").unwrap();
        d.set_property(id, "Position", Value::Vector3(pos)).unwrap();
        let mut vm = Runtime::new().unwrap();
        let mut logs = vm.start(&mut d);
        logs.extend(vm.tick(&mut d, 0.016));
        let hud = d.children(d.service(C::StarterGui))[0];
        assert!(
            matches!(d.property(hud,"Text"),Some(Value::Text(t)) if t.contains(expected)),
            "{logs:?}"
        );
    }
}

#[test]
fn creates_and_respects_locks() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let lines=vm.run(&mut d,None,r#"local p=Instance.new("Part",game:GetService("Workspace"));p.Name="LuauBlock";p.Anchored=true;warn(p.Name)"#);
    assert_eq!(lines, vec![Message::Warn("LuauBlock".into())]);
    let id = *d.children(d.service(C::Workspace)).last().unwrap();
    d.set_property(id, "Locked", Value::Bool(true)).unwrap();
    assert!(matches!(
        vm.run(&mut d, None, "workspace.LuauBlock.Name='changed'")
            .first(),
        Some(Message::Error(_))
    ));
    assert_eq!(d.name(id), Some("LuauBlock"));
}
/// Syntax check enabled scripts without running project code.
pub fn validate(d: &DataModel) -> Result<()> {
    let lua = Lua::new();
    let mut stack = vec![d.root()];
    while let Some(id) = stack.pop() {
        stack.extend(d.children(id));
        if d.property(id, "Disabled") == Some(&Value::Bool(true)) {
            continue;
        }
        if let Some(Value::Text(text)) = d.property(id, "Source") {
            lua.load(text)
                .set_name(d.name(id).unwrap_or("Script"))
                .into_function()?;
        }
    }
    Ok(())
}
#[test]
fn syntax_check() {
    let mut d = DataModel::new();
    let id = d.children(d.service(C::ServerScriptService))[0];
    d.set_property(id, "Source", Value::Text("local =".into()))
        .unwrap();
    assert!(validate(&d).is_err());
    d.set_property(id, "Disabled", Value::Bool(true)).unwrap();
    validate(&d).unwrap();
}

#[test]
fn workspace_queries_observe_script_writes() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        r#"
local v=Vector3.new
local hit=workspace:Raycast(v(20,10,0),v(0,-15,0))
assert(hit.Instance==workspace.Baseplate and math.abs(hit.Distance-10)<0.01)
assert(workspace:Raycast(v(20,10,0),v(0,-1,0))==nil)
assert(#workspace:GetPartBoundsInBox(v(0,1,0),v(1,1,1))==1)
workspace.SpawnLocation.Position=v(0,-2,0)
assert(workspace:GetPartsInPart(workspace.SpawnLocation)[1]==workspace.Baseplate)
"#,
    );
    assert!(logs.is_empty(), "{logs:?}");
}

#[test]
fn contact_connections() {
    use purna_physics::Touch;
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        r#"
local p=workspace.SpawnLocation
p.Touched:Once(function(other) print(other.Name) end)
local c=p.Touched:Connect(function() error("disconnected") end)
c:Disconnect()
p.TouchEnded:Connect(function() print("end") end)
"#,
    );
    assert!(logs.is_empty(), "{logs:?}");
    let ws = d.service(C::Workspace);
    let child = |c| {
        *d.children(ws)
            .iter()
            .find(|&&id| d.class(id) == Some(c))
            .unwrap()
    };
    let pair = (child(C::Part), child(C::SpawnLocation));
    let logs = vm.contacts(
        &mut d,
        &[
            Touch::Touched(pair),
            Touch::TouchEnded(pair),
            Touch::Touched(pair),
        ],
    );
    assert_eq!(
        logs,
        [
            Message::Print("Baseplate".into()),
            Message::Print("end".into())
        ]
    );
}
#[test]
fn humanoid_death_and_respawn() {
    let mut d = DataModel::new();
    let player = purna_physics::spawn(&mut d);
    let mut w = purna_physics::World::default();
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        r#"
local h=workspace.Player.Humanoid
h.WalkSpeed=8
h.Died:Connect(function() print("Died") end)
h.Health=0
"#,
    );
    assert!(logs.is_empty(), "{logs:?}");
    let mut events = vec![];
    for _ in 0..70 {
        w.advance(&mut d, Some(player), 1. / 60., [0., 0.], false);
        events.extend(vm.contacts(&mut d, w.events()));
    }
    assert_eq!(events, [Message::Print("Died".into())]);
    let h = d.children(player)[0];
    assert_eq!(d.property(h, "Health"), Some(&Value::Number(100.)));
    for _ in 0..10 {
        w.advance(&mut d, Some(player), 1. / 60., [1., 0.], false);
    }
    let Some(Value::Vector3(pos)) = d.property(player, "Position") else {
        panic!()
    };
    assert!((pos[0] - 8. / 6.).abs() < 0.05, "{pos:?}");
}

#[test]
fn services_advance_on_simulation_time() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let init = vm.run(
        &mut d,
        None,
        r#"
        local h=game:GetService('RunService').Heartbeat
        local n=0
        local c=h:Connect(function() n+=1 end)
        h:Once(function() c:Disconnect() end)
        local skip=task.delay(0,function() error('cancel failed') end)
        task.cancel(skip)
        local light=game:GetService('Lighting')
        local t=game:GetService('TweenService'):Create(light,TweenInfo.new(1),{ClockTime=18})
        t.Completed:Once(function(state) print(state) end)
        t:Play()
        task.delay(1,function() print(n) end)
        task.wait(0.5)
        print('awake')
    "#,
    );
    assert_eq!(init, vec![]);
    assert_eq!(vm.tick(&mut d, 0.5), vec![Message::Print("awake".into())]);
    assert_eq!(
        d.property(d.service(C::Lighting), "ClockTime"),
        Some(&Value::Number(16.))
    );
    assert_eq!(
        vm.tick(&mut d, 0.5),
        vec![
            Message::Print("1".into()),
            Message::Print("Completed".into())
        ]
    );
}

#[test]
fn module_cache_and_cycles() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let id = d.create(C::ModuleScript, d.service(C::Workspace)).unwrap();
    d.set_property(id, "Source", Value::Text("return require(script)".into()))
        .unwrap();
    let logs = vm.run(&mut d, None, "require(workspace.ModuleScript)");
    assert!(matches!(logs.first(),Some(Message::Error(e)) if e.contains("circular require")));
    d.set_property(id, "Source", Value::Text("return {}".into()))
        .unwrap();
    assert_eq!(
        vm.run(
            &mut d,
            None,
            "assert(require(workspace.ModuleScript)==require(workspace.ModuleScript))"
        ),
        vec![]
    );
}

#[test]
fn players_follow_the_session_character() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    assert_eq!(
        vm.run(&mut d, None, "assert(#game.Players:GetPlayers()==0)"),
        vec![]
    );
    vm.set_character(purna_physics::spawn(&mut d)).unwrap();
    assert_eq!(vm.run(&mut d,None,"local p=game:GetService('Players');assert(p.LocalPlayer.Character==workspace.Player and p:GetPlayerFromCharacter(workspace.Player)==p:GetPlayers()[1])"),vec![]);
}

#[test]
fn starter_round_trip_and_controls() {
    let mut d = DataModel::from_purna(&DataModel::new().to_purna().unwrap()).unwrap();
    validate(&d).unwrap();
    let mut vm = Runtime::new().unwrap();
    let (body, logs) = vm.start_player(&mut d, None);
    assert!(logs.is_empty(), "{logs:?}");
    let body = body.unwrap();
    assert_eq!(vm.started, 1);
    let root = d.child(body, "HumanoidRootPart").unwrap();
    let h = d.child(body, "Humanoid").unwrap();
    assert_eq!(
        d.property(root, "Position"),
        Some(&Value::Vector3([0., 3.15, 0.]))
    );
    assert!(d.child(body, "LeftFoot").is_some());
    assert!(d.child(body, "Animate").is_some());
    let logs = vm.run(
        &mut d,
        None,
        r#"local h=workspace.Player.Humanoid
 h.Running:Connect(function(n) if n>0 then print('moving') end end)
 h.Jumping:Connect(function(b) if b then print('jump') end end)"#,
    );
    assert!(logs.is_empty(), "{logs:?}");
    vm.input(&["W", "Space"], [0., 0.]).unwrap();
    let logs = vm.tick(&mut d, 0.016);
    assert_eq!(
        logs,
        vec![
            Message::Print("moving".into()),
            Message::Print("jump".into())
        ]
    );
    assert_eq!(
        d.property(h, "MoveDirection"),
        Some(&Value::Vector3([0., 0., -1.]))
    );
    let logs=vm.run(&mut d,None,"assert(workspace.Camera.CameraSubject==workspace.Player.HumanoidRootPart and workspace.Camera.CFrame.Position.Z>0)");
    assert!(logs.is_empty(), "{logs:?}");
    vm.input(&["Right"], [10., 2.]).unwrap();
    assert!(vm.tick(&mut d, 0.016).is_empty());
    assert!(
        matches!(d.property(h,"MoveDirection"),Some(Value::Vector3([x,_,z])) if *x>0.9 && *z!=0.)
    );
    d.set_property(h, "Health", Value::Number(0.)).unwrap();
    assert!(vm.tick(&mut d, 0.016).is_empty());
    assert_eq!(
        d.property(h, "MoveDirection"),
        Some(&Value::Vector3([0.; 3]))
    );
}
#[test]
fn broken_avatar_has_no_fallback() {
    let mut d = DataModel::new();
    let starter = d.service(C::StarterPlayer);
    let modules = d.child(starter, "StarterPlayerScripts").unwrap();
    let avatar = d.child(modules, "Avatar").unwrap();
    d.set_property(
        avatar,
        "Source",
        Value::Text("error('broken avatar')".into()),
    )
    .unwrap();
    let mut vm = Runtime::new().unwrap();
    let (body, logs) = vm.start_player(&mut d, None);
    assert!(body.is_none());
    assert!(matches!(&logs[..],[Message::Error(t)] if t.contains("broken avatar")));
    assert_eq!(vm.started, 0);
}
#[test]
fn clone_parent_destroy_and_wait() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        r#"
 local a=Instance.new('Folder',workspace)
 local b=Instance.new('Part',a)
 b.Name='Box'
 local c=a:Clone()
 assert(c.Parent==nil and #c:GetChildren()==1 and c.Box~=b)
 c.Parent=workspace
 c:Destroy()
 assert(not c.Parent)
 task.delay(.01,function() b.Name='Ready' end)
 assert(a:WaitForChild('Ready',1)==b)
 print('ready')"#,
    );
    assert!(logs.is_empty(), "{logs:?}");
    assert_eq!(vm.tick(&mut d, 0.02), vec![Message::Print("ready".into())]);
}

/// Return a 1-based Luau syntax diagnostic without running the source.
pub fn syntax_error(name: &str, source: &str) -> Option<(usize, String)> {
    let error = Lua::new()
        .load(source)
        .set_name(name)
        .into_function()
        .err()?
        .to_string();
    let line = error
        .split(':')
        .find_map(|n| n.trim().parse::<usize>().ok())
        .unwrap_or(1);
    Some((line, format!("{name}:{line}  {error}")))
}
#[test]
fn diagnostic_line() {
    assert_eq!(syntax_error("Broken", "local a=2\nlocal = 1").unwrap().0, 2);
    assert!(syntax_error("Ok", "return 2").is_none());
}
#[test]
fn luau_drives_rapier_and_animation() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let mut world = purna_physics::World::default();
    let (body, logs) = vm.start_player(&mut d, Some([3., 3.15, 0.]));
    assert!(logs.is_empty(), "{logs:?}");
    let body = body.unwrap();
    let root = d.child(body, "HumanoidRootPart").unwrap();
    let h = d.child(body, "Humanoid").unwrap();
    let arm = d.child(body, "LeftUpperArm").unwrap();
    d.set_property(h, "WalkSpeed", Value::Number(6.)).unwrap();
    for i in 0..32 {
        let keys: &[&str] = if i < 10 {
            &[]
        } else if i == 26 {
            &["W", "Space"]
        } else {
            &["W"]
        };
        vm.input(keys, [0.; 2]).unwrap();
        let logs = vm.tick(&mut d, 1. / 60.);
        assert!(logs.is_empty(), "{logs:?}");
        let Some(Value::Vector3([x, _, z])) = d.property(h, "MoveDirection").cloned() else {
            panic!()
        };
        let jump = d.property(h, "Jump") == Some(&Value::Bool(true));
        world.advance(&mut d, Some(root), 1. / 60., [x, z], jump);
    }
    let pos = d.property(root, "Position");
    assert!(
        matches!(pos,Some(Value::Vector3([x,y,z])) if (*x-3.).abs()<0.1 && *y>4. && (*z+2.2).abs()<0.2),
        "{pos:?}"
    );
    assert_ne!(d.property(arm, "Rotation"), Some(&Value::Vector3([0.; 3])));
}

#[test]
fn failed_build_rolls_back_partial_objects() {
    let mut d = DataModel::new();
    let folder = d
        .child(d.service(C::StarterPlayer), "StarterPlayerScripts")
        .unwrap();
    let avatar = d.child(folder, "Avatar").unwrap();
    d.set_property(
        avatar,
        "Source",
        Value::Text(
            "return {build=function() Instance.new('Model',workspace);error('partial') end}".into(),
        ),
    )
    .unwrap();
    let before = d.to_purna().unwrap();
    let mut client = Runtime::new().unwrap();
    let (body, logs) = client.start_player(&mut d, None);
    assert_eq!(body, None);
    assert!(matches!(&logs[..],[Message::Error(t)] if t.contains("partial")));
    assert_eq!(d.to_purna().unwrap(), before);
}
#[test]
fn client_and_server_only_count_live_entry_points() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let sss = d.service(C::ServerScriptService);
    let default = d.children(sss)[0];
    d.set_property(default, "Disabled", Value::Bool(true))
        .unwrap();
    for (kind, text) in [(C::Script, "server"), (C::LocalScript, "client")] {
        let id = d.create(kind, ws).unwrap();
        d.set_property(id, "Source", Value::Text(format!("print('{text}')")))
            .unwrap();
    }
    let mut server = Runtime::new().unwrap();
    let mut client = Runtime::new().unwrap();
    let (_, messages) = client.start_player(&mut d, None);
    assert_eq!(messages, vec![Message::Print("client".into())]);
    assert_eq!(client.started, 2);
    assert_eq!(server.start(&mut d), vec![Message::Print("server".into())]);
    assert_eq!(server.started, 1);
    let logs = server.run(
        &mut d,
        None,
        "task.spawn(function() error('async error') end)",
    );
    assert!(matches!(&logs[..],[Message::Error(t)] if t.contains("async error")));
}
#[test]
fn reflected_base_and_invalid_member() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs=vm.run(&mut d,None,"assert(workspace.Baseplate:IsA('BasePart')); assert(not workspace.Baseplate:IsA('Folder'))");
    assert!(logs.is_empty(), "{logs:?}");
    let logs = vm.run(&mut d, None, "print(workspace.Baseplate.NoSuchProperty)");
    assert!(
        matches!(&logs[..],[Message::Error(text)] if text.contains("is not a valid member of Part")&&!text.contains("stack traceback")),
        "{logs:?}"
    );
}
#[test]
fn property_signals_are_deferred_and_once() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run(
        &mut d,
        None,
        r#"local p=workspace.Baseplate
 local s=p:GetPropertyChangedSignal('Transparency')
 assert(s==p:GetPropertyChangedSignal('Transparency'))
 s:Once(function() print('once') end)
 s:Connect(function() print('changed') end)
 p.Transparency=0.5;p.Transparency=0.5;p.Transparency=0.8"#,
    );
    assert!(logs.is_empty(), "{logs:?}");
    assert_eq!(
        vm.tick(&mut d, 0.01),
        ["once", "changed", "changed"].map(|m| Message::Print(m.into()))
    );
}
#[test]
fn supported_constructors_and_material_ids() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run(
        &mut d,
        None,
        r#"
local p=Instance.new('Part',workspace)
p.Material=Enum.Material.Wood
assert(p.Material==1)
local value=Instance.new('StringValue',p)
value.Value='ok'
assert(value.Value=='ok')
assert(not pcall(function() Instance.new('Animator',p) end))
"#,
    );
    assert!(logs.is_empty(), "{logs:?}");
}
