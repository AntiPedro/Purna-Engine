// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Session-local Luau VM. Scene ownership is lent to the VM only during calls.
mod cframe;
mod cpp;
mod error_text;
mod number_format;
mod remote;
mod sdk;
mod services;
pub use cpp::{
    compile as compile_cpp, cpp_sources, find_sdk as find_wasi_sdk, is_cpp,
    is_ready as is_cpp_ready, module_key, preload as preload_cpp, HEADER as CPP_HEADER,
    TEMPLATE as CPP_TEMPLATE,
};
use mlua::{
    Error, Function, Lua, MetaMethod, MultiValue, Result, UserData, UserDataMethods, Value as L,
    Vector,
};
use purna_core::{ClassName as C, DataModel, InstanceId, Value};
pub use remote::{Packet, Wire};
pub use sdk::{
    allow_download as allow_sdk_download, download_allowed as sdk_download_allowed,
    ensure as ensure_wasi_sdk, status as sdk_status,
};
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
mod object;
/// A Luau-side helper (events, invoke callbacks) registered by `services::BOOT`.
fn hook(lua: &Lua, name: &str) -> Result<Function> {
    lua.named_registry_value::<mlua::Table>("hooks")?.get(name)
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
    if cpp::is_cpp(&source) {
        return Err(Error::runtime(
            "require of a C++ ModuleScript is not supported",
        ));
    }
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

#[derive(Clone, Copy)]
enum Context {
    Edit,
    Client,
    Server,
}
pub struct Runtime {
    pub started: usize,
    advance: Function,
    lua: Lua,
    updates: Vec<(String, Function)>,
    cpp: Vec<cpp::Script>,
    hovered: Vec<InstanceId>,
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
                if d.locked(parent) || d.len() >= purna_core::MAX_SCRIPT_INSTANCES {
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
        let filters = lua.create_table()?;
        filters.set("Exclude", 0)?;
        filters.set("Include", 1)?;
        filters.set_readonly(true);
        enums.set("RaycastFilterType", filters)?;
        let priority = lua.create_table()?;
        for (name, value) in [
            ("Idle", 0),
            ("Movement", 1),
            ("Action", 2),
            ("Action2", 3),
            ("Action3", 4),
            ("Action4", 5),
            ("Core", 1000),
        ] {
            priority.set(name, value)?;
        }
        priority.set_readonly(true);
        enums.set("AnimationPriority", priority)?;
        for (enum_name, names) in [
            (
                "NormalId",
                &["Right", "Top", "Back", "Left", "Bottom", "Front"][..],
            ),
            (
                "RollOffMode",
                &["Inverse", "Linear", "LinearSquare", "InverseTapered"][..],
            ),
        ] {
            let table = lua.create_table()?;
            for (i, name) in names.iter().enumerate() {
                table.set(*name, i)?;
            }
            table.set_readonly(true);
            enums.set(enum_name, table)?;
        }
        enums.set_readonly(true);
        lua.globals().set("Enum", enums)?;
        cframe::install(&lua)?;
        lua.set_app_data(Context::Edit);
        lua.globals().set(
            "purnaContext",
            lua.create_function(|l, ()| {
                Ok(match *l.app_data_ref::<Context>().unwrap() {
                    Context::Edit => "edit",
                    Context::Client => "client",
                    Context::Server => "server",
                })
            })?,
        )?;
        lua.globals().set(
            "purnaTagged",
            lua.create_function(|l, key: String| {
                let d = l.app_data_ref::<DataModel>().unwrap();
                l.create_sequence_from(d.tagged(key.trim()).into_iter().map(Object))
            })?,
        )?;
        lua.globals().set(
            "purnaClass",
            lua.create_function(|l, class: String| {
                let d = l.app_data_ref::<DataModel>().unwrap();
                let found = remote::of_class(&d, &class);
                let list = l.create_table()?;
                for id in found {
                    let pair = l.create_table()?;
                    pair.raw_set(1, Object(id))?;
                    pair.raw_set(2, format!("{id:?}"))?;
                    list.raw_push(pair)?;
                }
                Ok(list)
            })?,
        )?;
        lua.globals().set(
            "purnaPlayer",
            lua.create_function(|l, ()| {
                l.named_registry_value::<Option<mlua::Table>>("local_player")
            })?,
        )?;
        let (extra, advance, wait, signal, properties, changed, hooks): (
            mlua::Table,
            Function,
            Function,
            Function,
            Function,
            Function,
            mlua::Table,
        ) = lua.load(services::BOOT).set_name("PurnaServices").eval()?;
        lua.globals().set("purnaTagged", L::Nil)?;
        lua.globals().set("purnaContext", L::Nil)?;
        lua.globals().set("purnaClass", L::Nil)?;
        lua.globals().set("purnaPlayer", L::Nil)?;
        lua.set_named_registry_value("property_signal", properties)?;
        lua.set_named_registry_value("property_changed", changed)?;
        lua.set_named_registry_value("wait_for_child", wait)?;
        lua.set_named_registry_value("humanoid_signal", signal)?;
        lua.set_named_registry_value("services", extra)?;
        lua.set_named_registry_value("hooks", hooks)?;
        lua.globals()
            .set("require", lua.create_function(require)?)?;
        lua.sandbox(true)?;
        Ok(Self {
            lua,
            advance,
            started: 0,
            updates: vec![],
            cpp: vec![],
            hovered: vec![],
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
        if cpp::is_cpp(source) {
            return match cpp::compile(&name, source) {
                Ok(wasm) => self.run_wasm(d, id, &name, &wasm),
                Err(e) => vec![Message::Error(format!("{name}: {e}"))],
            };
        }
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
    /// Runs a script that is already compiled to WebAssembly (what C++ scripts become).
    pub fn run_wasm(
        &mut self,
        d: &mut DataModel,
        id: Option<InstanceId>,
        name: &str,
        wasm: &[u8],
    ) -> Vec<Message> {
        let (root, ws) = (d.root(), d.service(C::Workspace));
        self.enter(d);
        let mut errors = vec![];
        let loaded = cpp::Script::load(&self.lua, name, id, root, ws, wasm).and_then(|mut s| {
            let r = s.start().and_then(|_| s.pump());
            r.map(|_| s)
        });
        match loaded {
            Ok(s) => {
                self.cpp.push(s);
                if id.is_some() {
                    self.started += 1;
                }
            }
            Err(e) => errors.push(Message::Error(format!("{name}: {e}"))),
        }
        let mut logs = self.leave(d);
        logs.extend(errors);
        logs
    }
    /// Delivers queued signal callbacks to C++ modules; a failing module is dropped.
    fn pump_cpp(&mut self, errors: &mut Vec<Message>) {
        self.cpp.retain_mut(|s| match s.pump() {
            Ok(()) => true,
            Err(e) => {
                errors.push(Message::Error(format!("{}: {e}", s.name)));
                false
            }
        });
    }
    /// Marks this VM as one half of a Play session: remote events and prompt signals are queued
    /// for [`Runtime::take_outbox`] instead of looping back into this VM.
    pub fn bridge(&mut self) -> Result<()> {
        hook(&self.lua, "bridge")?.call::<()>(true)
    }
    /// Packets this VM wants delivered to its peer.
    pub fn take_outbox(&mut self) -> Vec<Packet> {
        let Ok(list) = hook(&self.lua, "drain").and_then(|f| f.call::<mlua::Table>(())) else {
            return vec![];
        };
        list.sequence_values::<mlua::Table>()
            .filter_map(|t| Packet::from_lua(&self.lua, &t.ok()?).ok())
            .collect()
    }
    /// Delivers packets from the peer VM; handlers run here.
    pub fn deliver(&mut self, d: &mut DataModel, packets: &[Packet]) -> Vec<Message> {
        if packets.is_empty() {
            return vec![];
        }
        self.enter(d);
        let mut errors = vec![];
        for packet in packets {
            let result = hook(&self.lua, "receive").and_then(|f| {
                let t = packet.to_lua(&self.lua)?;
                f.call::<()>(t)
            });
            if let Err(e) = result {
                errors.push(Message::Error(error_text::roblox_message(&e)));
            }
        }
        let mut logs = self.leave(d);
        logs.extend(errors);
        logs
    }
    /// Fires `MouseClick` (or `RightMouseClick`) on the ClickDetectors of `part` when the local
    /// player is within their `MaxActivationDistance`.
    pub fn click(&mut self, d: &mut DataModel, part: InstanceId, right: bool) -> Vec<Message> {
        self.detectors(d, part, |lua, id, obj, player| {
            hook(lua, "click")?.call::<bool>((format!("{id:?}"), obj, right, player))?;
            Ok(())
        })
    }
    /// Reports the part under the cursor so ClickDetectors fire `MouseHoverEnter`/`Leave`.
    pub fn hover(&mut self, d: &mut DataModel, part: Option<InstanceId>) -> Vec<Message> {
        let now: Vec<InstanceId> = part
            .map(|p| {
                d.children(p)
                    .iter()
                    .copied()
                    .filter(|&c| d.class(c) == Some(C::ClickDetector))
                    .collect()
            })
            .unwrap_or_default();
        let before = std::mem::take(&mut self.hovered);
        let mut logs = vec![];
        for (list, entering) in [(&before, false), (&now, true)] {
            let other = if entering { &before } else { &now };
            for &id in list.iter().filter(|i| !other.contains(i)) {
                logs.extend(self.detector_call(d, id, move |lua, id, obj, player| {
                    hook(lua, "hover")?.call::<bool>((format!("{id:?}"), obj, entering, player))?;
                    Ok(())
                }));
            }
        }
        self.hovered = now;
        logs
    }
    fn detector_call(
        &mut self,
        d: &mut DataModel,
        id: InstanceId,
        f: impl Fn(&Lua, InstanceId, Object, Option<mlua::Table>) -> Result<()>,
    ) -> Vec<Message> {
        self.enter(d);
        let result = self
            .lua
            .named_registry_value::<Option<mlua::Table>>("local_player")
            .and_then(|player| f(&self.lua, id, Object(id), player));
        let mut logs = self.leave(d);
        if let Err(e) = result {
            logs.push(Message::Error(error_text::roblox_message(&e)));
        }
        logs
    }
    fn detectors(
        &mut self,
        d: &mut DataModel,
        part: InstanceId,
        f: impl Fn(&Lua, InstanceId, Object, Option<mlua::Table>) -> Result<()>,
    ) -> Vec<Message> {
        let found: Vec<InstanceId> = d
            .children(part)
            .iter()
            .copied()
            .filter(|&c| d.class(c) == Some(C::ClickDetector))
            .collect();
        found
            .into_iter()
            .flat_map(|id| self.detector_call(d, id, &f))
            .collect()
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
        self.lua.set_app_data(Context::Client);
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
                self.lua.set_app_data(Context::Edit);
                *d = snapshot;
                let _ = self.lua.unset_named_registry_value("local_player");
                logs.push(Message::Error(error_text::roblox_message(&e)));
                (None, logs)
            }
        }
    }
    pub fn start(&mut self, d: &mut DataModel) -> Vec<Message> {
        self.lua.set_app_data(Context::Server);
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
        self.pump_cpp(&mut errors);
        let mut logs = self.leave(d);
        logs.extend(errors);
        logs
    }
    pub fn tick(&mut self, d: &mut DataModel, dt: f32) -> Vec<Message> {
        let mut logs = self.pre_simulation(d, dt);
        if dt.is_finite() && dt >= 0. {
            logs.extend(self.post_simulation(d, dt));
        }
        logs
    }
    pub fn post_simulation(&mut self, d: &mut DataModel, dt: f32) -> Vec<Message> {
        if !dt.is_finite() || dt < 0. {
            return vec![Message::Error("invalid frame time".into())];
        }
        self.enter(d);
        let result = self.advance.call::<()>((dt, true));
        let mut errors = vec![];
        if let Err(e) = result {
            errors.push(Message::Error(error_text::roblox_message(&e)));
        }
        self.pump_cpp(&mut errors);
        let mut logs = self.leave(d);
        logs.extend(errors);
        logs
    }
    pub fn pre_simulation(&mut self, d: &mut DataModel, dt: f32) -> Vec<Message> {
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
        self.cpp.retain_mut(|s| match s.update(dt) {
            Ok(()) => true,
            Err(e) => {
                errors.push(Message::Error(format!("{}: {e}", s.name)));
                false
            }
        });
        self.pump_cpp(&mut errors);
        let mut logs = self.leave(d);
        logs.extend(errors);
        logs
    }
}
mod diagnostics;
pub use diagnostics::{syntax_error, validate};
#[cfg(test)]
mod class_tests;
#[cfg(test)]
mod cpp_tests;
#[cfg(test)]
mod tests;
