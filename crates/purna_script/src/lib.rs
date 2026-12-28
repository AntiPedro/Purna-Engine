// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Per-session C++ modules with a native scene and event API.
mod api;
mod cpp;
mod error_text;
mod gameplay;
pub mod language;
pub mod number_format;
mod player;
mod query;
mod remote;
pub use remote::Remote;
mod sdk;
mod services;
mod timeline;
pub use api::ref_targets as reference_target;
use api::*;
pub use cpp::cached_cpp_error;
pub use cpp::file_name as script_file_name;
pub use cpp::{
    compile as compile_cpp, cpp_sources, expand as expand_cpp, find_sdk as find_wasi_sdk, is_cpp,
    is_ready as is_cpp_ready, module_key, preload as preload_cpp, HEADER as CPP_HEADER,
    TEMPLATE as CPP_TEMPLATE,
};
use purna_core::{ClassName as C, DataModel, InstanceId, Value};
pub use sdk::{
    allow_download as allow_sdk_download, download_allowed as sdk_download_allowed,
    ensure as ensure_wasi_sdk, status as sdk_status,
};
pub use services::{particle_origin, ParticleBatch};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
pub use timeline::sample_timeline;

#[derive(Debug, PartialEq)]
pub enum Message {
    Print(String),
    Warn(String),
    Error(String),
}

type Shared = Arc<Mutex<Api>>;
type Deliveries = Mutex<Vec<(u32, Vec<ScriptValue>)>>;
struct Listener {
    target: Key,
    event: String,
    callback: u32,
    queue: Weak<Deliveries>,
}
#[derive(Clone, Debug)]
pub struct Packet {
    target: Key,
    to: Option<InstanceId>,
    event: String,
    args: Vec<ScriptValue>,
}
impl Packet {
    pub fn unreliable(&self, m: &DataModel) -> bool {
        matches!(self.target,Key::Obj(id) if m.class(id)==Some(C::UnreliableRemoteEvent))
    }
}
#[derive(Default)]
struct Api {
    d: DataModel,
    world: purna_physics::World,
    post_world: Box<purna_physics::World>,
    log: Vec<Message>,
    held: HashMap<Id, ScriptValue>,
    pending: Vec<(cpp::Queue, u32, Vec<ScriptValue>)>,
    listeners: BTreeMap<i32, Listener>,
    serial: i32,
    bridged: bool,
    /// A real transport with several players is attached.
    networked: bool,
    outbox: Vec<Packet>,
    character: Option<Id>,
    context: &'static str,
    keys: HashSet<String>,
    pressed: HashSet<String>,
    pending_presses: HashSet<String>,
    canvas: Option<Arc<str>>,
    delta: [f32; 2],
    time: f64,
    player: Option<player::Controller>,
    systems: services::Systems,
    gameplay: gameplay::Gameplay,
    /// Viewport size in pixels, for `AbsolutePosition` and `AbsoluteSize`.
    screen: [f32; 2],
    /// The focused `TextBox`.
    focus: Option<Id>,
    /// Arguments of the last `SoundService:SetListener`.
    listener: Vec<ScriptValue>,
}
impl Api {
    fn detector(&mut self, i: Id, k: &str) {
        self.mirror(i, k, &[self.local()])
    }
    fn mirror(&mut self, i: Id, k: &str, args: &[ScriptValue]) {
        self.fire(Key::Obj(i), k, args);
        if self.bridged {
            self.send(Key::Obj(i), k, args)
        }
    }
    fn connect(
        &mut self,
        target: Key,
        event: String,
        callback: u32,
        queue: &cpp::Queue,
    ) -> ApiResult<i32> {
        if matches!(&target,Key::Obj(i)|Key::Property(i,_) if self.d.class(*i).is_none()) {
            return Err("removed instance".into());
        }
        if matches!(
            event.as_str(),
            "OnInvoke" | "OnServerInvoke" | "OnClientInvoke"
        ) {
            let expected = if event == "OnInvoke" {
                C::BindableFunction
            } else {
                C::RemoteFunction
            };
            if !matches!(&target,Key::Obj(i) if self.d.class(*i)==Some(expected)) {
                return Err(format!("{event} requires {}", expected.name()).into());
            }
            if self.has_listener(&target, &event) {
                return Err("invoke handler already registered".into());
            }
        }
        self.serial = self
            .serial
            .checked_add(1)
            .ok_or("connection ids exhausted")?;
        self.listeners.insert(
            self.serial,
            Listener {
                target,
                event,
                callback,
                queue: Arc::downgrade(queue),
            },
        );
        Ok(self.serial)
    }
    fn prune_removed(&mut self) {
        self.listeners.retain(|_, l| {
            l.queue.strong_count() > 0
                && !matches!(&l.target,Key::Obj(i)|Key::Property(i,_) if self.d.class(*i).is_none())
        });
        self.focus = self.focus.filter(|&i| self.d.class(i).is_some());
        self.held.retain(|&i, _| self.d.class(i).is_some());
    }
    fn move_focus(&mut self, next: Option<Id>, enter: bool) {
        if self.focus == next {
            return;
        }
        if let Some(old) = self.focus.take() {
            if self.d.class(old).is_some() {
                self.mirror(old, "FocusLost", &[ScriptValue::Boolean(enter)])
            }
        }
        self.focus = next;
        if let Some(new) = next {
            self.mirror(new, "Focused", &[])
        }
    }
    fn has_listener(&self, target: &Key, event: &str) -> bool {
        self.listeners
            .values()
            .any(|l| &l.target == target && l.event == event)
    }
    fn fire(&self, target: Key, event: &str, args: &[ScriptValue]) {
        for l in self
            .listeners
            .values()
            .filter(|l| l.target == target && l.event == event)
        {
            if let Some(q) = l.queue.upgrade() {
                let mut q = q.lock().unwrap();
                if q.len() < 4096 {
                    q.push((l.callback, args.to_vec()))
                }
            }
        }
    }
    fn send(&mut self, target: Key, event: &str, args: &[ScriptValue]) {
        self.send_to(None, target, event, args)
    }
    fn send_to(&mut self, to: Option<InstanceId>, target: Key, event: &str, args: &[ScriptValue]) {
        if self.bridged {
            if self.outbox.len() < 4096 {
                self.outbox.push(Packet {
                    target,
                    to,
                    event: event.into(),
                    args: args.to_vec(),
                })
            }
        } else {
            self.fire(target, event, args)
        }
    }
    fn defer(&mut self, key: Key, args: Vec<ScriptValue>) {
        for l in self
            .listeners
            .values()
            .filter(|l| l.target == key && l.event == "Changed")
        {
            if let Some(q) = l.queue.upgrade() {
                if self.pending.len() < 4096 {
                    self.pending.push((q, l.callback, args.clone()))
                }
            }
        }
    }
    fn changed(&mut self, id: Id, k: &str) {
        self.defer(Key::Property(id, k.into()), vec![]);
        if k == "Value" {
            if let Ok(v) = self.get(&ScriptValue::obj(id), k) {
                self.defer(Key::Obj(id), vec![v])
            }
        }
    }
}
pub struct Runtime {
    pub started: usize,
    api: Shared,
    cpp: Vec<cpp::Script>,
    hovered: Vec<Id>,
}
impl Runtime {
    pub fn new() -> ApiResult<Self> {
        Ok(Self {
            started: 0,
            api: Arc::new(Mutex::new(Api {
                context: "Edit",
                ..Default::default()
            })),
            cpp: vec![],
            hovered: vec![],
        })
    }
    fn enter(&self, d: &mut DataModel) {
        let mut api = self.api.lock().unwrap();
        std::mem::swap(&mut api.d, d);
        api.prune_removed();
    }
    fn leave(&self, d: &mut DataModel) -> Vec<Message> {
        let mut api = self.api.lock().unwrap();
        std::mem::swap(&mut api.d, d);
        std::mem::take(&mut api.log)
    }
    pub fn run(&mut self, d: &mut DataModel, id: Option<Id>, source: &str) -> Vec<Message> {
        if source.trim().is_empty() {
            return vec![];
        }
        let name = id
            .and_then(|i| d.name(i))
            .unwrap_or("CommandBar")
            .to_owned();
        match cpp::expand(d, source).and_then(|s| cpp::compile(&name, &s)) {
            Ok(wasm) => self.run_wasm(d, id, &name, &wasm),
            Err(e) => vec![Message::Error(format!(
                "{name}: {}",
                error_text::roblox_message(&std::io::Error::other(e))
            ))],
        }
    }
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
        let loaded = cpp::Script::load(&self.api, name, id, root, ws, wasm).and_then(|mut s| {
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
            Err(e) => errors.push(Message::Error(format!(
                "{name}: {}",
                error_text::roblox_message(&std::io::Error::other(e))
            ))),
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

    /// Delivers a GUI signal raised by the host (click, hover, scroll ...).
    pub fn gui(
        &mut self,
        d: &mut DataModel,
        id: Id,
        event: &str,
        point: Option<[f32; 2]>,
    ) -> Vec<Message> {
        self.enter(d);
        {
            let mut a = self.api.lock().unwrap();
            if a.d.class(id).is_some() {
                let args: Vec<_> = point
                    .into_iter()
                    .flat_map(|[x, y]| {
                        [ScriptValue::Number(x.into()), ScriptValue::Number(y.into())]
                    })
                    .collect();
                a.mirror(id, event, &args)
            }
        }
        self.finish(d)
    }
    /// The focused `TextBox`, if any.
    pub fn focus(&self) -> Option<Id> {
        self.api.lock().unwrap().focus
    }
    /// Moves keyboard focus, raising `FocusLost(enterPressed)` and `Focused`.
    pub fn set_focus(&mut self, d: &mut DataModel, next: Option<Id>, enter: bool) -> Vec<Message> {
        self.enter(d);
        self.api.lock().unwrap().move_focus(next, enter);
        self.finish(d)
    }
    pub fn canvas(&self) -> Option<Arc<str>> {
        self.api.lock().unwrap().canvas.clone()
    }
    pub fn set_screen(&mut self, size: [f32; 2]) {
        self.api.lock().unwrap().screen = size;
    }
    pub fn set_character(&mut self, id: Id) -> ApiResult<()> {
        self.api.lock().unwrap().character = Some(id);
        Ok(())
    }
    pub fn bridge(&mut self) -> ApiResult<()> {
        self.api.lock().unwrap().bridged = true;
        Ok(())
    }
    pub fn take_outbox(&mut self) -> Vec<Packet> {
        std::mem::take(&mut self.api.lock().unwrap().outbox)
    }
    pub fn deliver(&mut self, d: &mut DataModel, packets: &[Packet]) -> Vec<Message> {
        self.enter(d);
        {
            let mut api = self.api.lock().unwrap();
            for p in packets {
                if matches!(p.event.as_str(), "OnServerInvoke" | "OnClientInvoke")
                    && !api.has_listener(&p.target, &p.event)
                {
                    if let Some(ScriptValue::Number(n)) = p.args.first() {
                        api.send(
                            Key::Reply(*n as u64),
                            "Result",
                            &[
                                ScriptValue::Boolean(false),
                                ScriptValue::String("no invoke handler".into()),
                            ],
                        );
                    }
                } else {
                    api.fire(p.target.clone(), &p.event, &p.args)
                }
            }
        }
        self.finish(d)
    }
    fn finish(&mut self, d: &mut DataModel) -> Vec<Message> {
        let mut errors = vec![];
        self.pump_cpp(&mut errors);
        let mut logs = self.leave(d);
        logs.extend(errors);
        logs
    }
    /// Preserve press edges sampled between two fixed simulation ticks.
    pub fn sample_keys(&self, keys: &[&str]) {
        let mut a = self.api.lock().unwrap();
        let next: HashSet<String> = keys.iter().map(|s| s.to_string()).collect();
        let Api {
            pending_presses,
            keys,
            ..
        } = &mut *a;
        pending_presses.extend(next.difference(keys).cloned());
        *keys = next;
    }
    pub fn input(&self, keys: &[&str], delta: [f32; 2]) -> ApiResult<()> {
        let mut a = self.api.lock().unwrap();
        let next: HashSet<String> = keys.iter().map(|s| s.to_string()).collect();
        let mut edges = std::mem::take(&mut a.pending_presses);
        edges.extend(next.difference(&a.keys).cloned());
        a.pressed = edges;
        a.keys = next;
        a.delta = delta;
        Ok(())
    }
    pub fn click(&mut self, d: &mut DataModel, part: Id, right: bool) -> Vec<Message> {
        self.enter(d);
        let mut a = self.api.lock().unwrap();
        for i in a.d.children(part).to_vec() {
            if a.d.class(i) == Some(C::ClickDetector) && a.near(i) {
                a.detector(
                    i,
                    if right {
                        "RightMouseClick"
                    } else {
                        "MouseClick"
                    },
                )
            }
        }
        drop(a);
        self.finish(d)
    }
    pub fn hover(&mut self, d: &mut DataModel, part: Option<Id>) -> Vec<Message> {
        self.enter(d);
        let mut a = self.api.lock().unwrap();
        let now: Vec<_> = part
            .into_iter()
            .flat_map(|p| a.d.children(p))
            .copied()
            .filter(|&i| a.d.class(i) == Some(C::ClickDetector) && a.near(i))
            .collect();
        for (list, other, k) in [
            (&self.hovered, &now, "MouseHoverLeave"),
            (&now, &self.hovered, "MouseHoverEnter"),
        ] {
            for &i in list {
                if !other.contains(&i) {
                    a.detector(i, k)
                }
            }
        }
        self.hovered = now;
        drop(a);
        self.finish(d)
    }
    pub fn start(&mut self, d: &mut DataModel) -> Vec<Message> {
        self.api.lock().unwrap().context = "Server";
        self.start_in(
            d,
            C::Script,
            vec![d.service(C::Workspace), d.service(C::ServerScriptService)],
            None,
        )
    }
    fn start_in(
        &mut self,
        d: &mut DataModel,
        class: C,
        mut stack: Vec<InstanceId>,
        already_started: Option<Id>,
    ) -> Vec<Message> {
        let mut logs = vec![];
        while let Some(id) = stack.pop() {
            stack.extend(d.children(id).iter().rev());
            let context = match (d.class(id), d.property(id, "RunContext")) {
                (Some(C::Script | C::LocalScript), Some(Value::Enum(1))) => Some(C::Script),
                (Some(C::Script | C::LocalScript), Some(Value::Enum(2))) => Some(C::LocalScript),
                (actual, _) => actual,
            };
            if already_started == Some(id) {
                continue;
            }
            if context == Some(class) && d.property(id, "Disabled") != Some(&Value::Bool(true)) {
                if let Some(Value::Text(src)) = d.property(id, "Source").cloned() {
                    logs.extend(self.run(d, Some(id), &src));
                }
            }
        }
        logs
    }
    pub fn listens_for_contacts(&self) -> bool {
        self.api
            .lock()
            .unwrap()
            .listeners
            .values()
            .any(|l| matches!(l.event.as_str(), "Touched" | "TouchEnded"))
    }
    pub fn contacts(&mut self, d: &mut DataModel, events: &[purna_physics::Touch]) -> Vec<Message> {
        use purna_physics::Touch;

        self.enter(d);
        for e in events {
            match *e {
                Touch::Died(i) => self.api.lock().unwrap().fire(Key::Obj(i), "Died", &[]),
                Touch::Touched((i, j)) | Touch::TouchEnded((i, j)) => {
                    let k = if matches!(e, Touch::Touched(_)) {
                        "Touched"
                    } else {
                        "TouchEnded"
                    };
                    let a = self.api.lock().unwrap();
                    a.fire(Key::Obj(i), k, &[ScriptValue::obj(j)]);
                    if i != j {
                        a.fire(Key::Obj(j), k, &[ScriptValue::obj(i)])
                    }
                }
            }
        }
        self.finish(d)
    }
    pub fn tick(&mut self, d: &mut DataModel, dt: f32) -> Vec<Message> {
        let mut logs = self.pre_simulation(d, dt);
        if dt.is_finite() && dt >= 0. {
            logs.extend(self.post_simulation(d, dt));
        }
        logs
    }
    /// Lend the completed simulation to read-only spatial queries for this callback batch.
    /// Impulses and queries after scene edits still use the script-local world.
    pub fn post_with_physics(
        &mut self,
        d: &mut DataModel,
        dt: f32,
        world: &mut Box<purna_physics::World>,
    ) -> Vec<Message> {
        std::mem::swap(&mut self.api.lock().unwrap().post_world, world);
        let result = self.post_simulation(d, dt);
        std::mem::swap(&mut self.api.lock().unwrap().post_world, world);
        result
    }
    pub fn post_simulation(&mut self, d: &mut DataModel, dt: f32) -> Vec<Message> {
        if !dt.is_finite() || dt < 0. {
            return vec![Message::Error("invalid frame time".into())];
        }
        self.enter(d);

        {
            let a = self.api.lock().unwrap();
            let run = Key::Service("RunService".into());
            let v = ScriptValue::Number(dt.into());
            a.fire(run.clone(), "PostSimulation", std::slice::from_ref(&v));
            a.fire(run.clone(), "Heartbeat", std::slice::from_ref(&v));

            a.fire(run, "RenderStepped", &[v]);
        }
        self.finish(d)
    }
    pub fn pre_simulation(&mut self, d: &mut DataModel, dt: f32) -> Vec<Message> {
        if !dt.is_finite() || dt < 0. {
            return vec![Message::Error("invalid frame time".into())];
        }
        self.enter(d);
        let mut errors = vec![];
        {
            let mut a = self.api.lock().unwrap();
            for (q, id, args) in std::mem::take(&mut a.pending) {
                q.lock().unwrap().push((id, args))
            }
        }
        self.pump_cpp(&mut errors);
        {
            let mut a = self.api.lock().unwrap();
            a.time += dt as f64;
            let run = Key::Service("RunService".into());
            a.fire(
                run.clone(),
                "Stepped",
                &[ScriptValue::Number(a.time), ScriptValue::Number(dt.into())],
            );
            a.fire(run, "PreSimulation", &[ScriptValue::Number(dt.into())]);
            if let Err(e) = a
                .controls()
                .and_then(|_| a.advance(dt as f64))
                .and_then(|_| a.game_step(dt as f64))
            {
                errors.push(Message::Error(e.to_string()))
            }
        }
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
pub use diagnostics::{diagnostics, explain, Diagnostic};
pub use diagnostics::{syntax_error, validate};
#[cfg(test)]
macro_rules! cpp {
    ($body:literal) => {
        concat!(
            include_str!("test_api.hpp"),
            "\nTask run(){\n",
            $body,
            "\nco_return;\n}\n"
        )
    };
}
#[cfg(test)]
mod class_tests;
#[cfg(test)]
mod cpp_tests;
#[cfg(test)]
mod tests;

#[test]
fn destroyed_children_lose_listeners_and_focus() {
    let mut a = Api::default();
    let parent =
        a.d.create(C::ScreenGui, a.d.service(C::StarterGui))
            .unwrap();
    let child = a.d.create(C::TextBox, parent).unwrap();
    let queue = cpp::Queue::default();
    a.focus = Some(child);
    a.connect(Key::Obj(child), "Focused".into(), 1, &queue)
        .unwrap();
    a.connect(
        Key::Property(child, "Text".into()),
        "Changed".into(),
        2,
        &queue,
    )
    .unwrap();
    a.call(&ScriptValue::obj(parent), "Destroy", &[]).unwrap();
    assert!(a.listeners.is_empty());
    assert!(a.focus.is_none());
    assert!(a
        .connect(Key::Obj(child), "Focused".into(), 3, &queue)
        .is_err());
}
