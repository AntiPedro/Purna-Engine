//! Editor-independent fixed-step simulation. Both VMs share the local DataModel.
#[cfg(feature = "audio")]
pub mod audio;
use purna_core::{DataModel, InstanceId, Value};
pub use purna_script::{particle_origin, ParticleBatch};
use purna_script::{Message, Runtime};
pub mod net;
mod network;
const DT: f64 = 1. / 120.;
/// Inputs sampled once per render frame.
#[derive(Default)]
pub struct Input<'a> {
    /// Held key names.
    pub keys: Vec<&'a str>,
    /// Relative look motion in pixels.
    pub mouse: [f32; 2],
}
/// Server-only, default player, or explicit spawn.
#[derive(Clone, Copy)]
pub enum Mode {
    Run,
    Test,
    Here([f32; 3]),
    /// Server scripts only, with remote events left for a network transport.
    Server,
}
/// A live simulation. Consuming it restores the edit snapshot.
pub struct Play {
    /// The server outbox belongs to a network transport.
    networked: bool,
    snapshot: DataModel,
    server: Runtime,
    client: Runtime,
    physics: Box<purna_physics::World>,
    body: Option<InstanceId>,
    acc: f64,
    mouse: [f32; 2],
    paused: bool,
    /// Context-tagged messages drained by the host.
    pub output: Vec<(&'static str, Message)>,
    /// Elapsed simulation steps.
    pub ticks: u64,
    /// Wall time per call to advance, excluding rendering and audio.
    pub frame_ms: [f64; 2],
    pub phase_ms: [f64; 9],
    network: network::Bridge,
    /// Whether the scene has a ClickDetector, so hosts only pick under the cursor when needed.
    pub detectors: bool,
    detector_tree: u64,
}
fn has_detectors(d: &DataModel) -> bool {
    let mut stack = vec![d.root()];
    while let Some(id) = stack.pop() {
        if d.class(id) == Some(purna_core::ClassName::ClickDetector) {
            return true;
        }
        stack.extend(d.children(id));
    }
    false
}
impl Play {
    pub fn editable_script(&self, id: InstanceId) -> bool {
        matches!(self.snapshot.property(id, "Source"), Some(Value::Text(_)))
            && !self.snapshot.locked(id)
    }
    pub fn canvas(&self) -> Option<std::sync::Arc<str>> {
        self.client.canvas().or_else(|| self.server.canvas())
    }
    pub fn particle_batches(&self, d: &DataModel) -> Vec<ParticleBatch> {
        let mut out = vec![];
        self.client.particle_batches(d, false, &mut out);
        self.server.particle_batches(d, true, &mut out);
        out
    }
    pub fn occupied_seat(&self) -> Option<InstanceId> {
        self.client.occupied_seat()
    }

    /// True if the undrained output contains a runtime error in either VM.
    pub fn has_errors(&self) -> bool {
        self.output
            .iter()
            .any(|(_, message)| matches!(message, Message::Error(_)))
    }

    /// Bootstrap player before scripts that look up Workspace.Player.
    pub fn start(d: &mut DataModel, mode: Mode) -> Result<Self, Box<dyn std::error::Error>> {
        let mut s = Self {
            snapshot: d.clone(),
            server: Runtime::new()?,
            client: Runtime::new()?,
            physics: Default::default(),
            body: None,
            acc: 0.,
            mouse: [0.; 2],
            paused: false,
            output: vec![("Studio", Message::Print("Play started".into()))],
            ticks: 0,
            frame_ms: [0.; 2],
            phase_ms: [0.; 9],
            network: Default::default(),
            networked: false,
            detectors: has_detectors(d),
            detector_tree: d.tree_revision(),
        };
        s.client.follow_scene_effects();
        if matches!(mode, Mode::Server) {
            s.server.networked()?;
            s.networked = true;
        }
        if !matches!(mode, Mode::Run | Mode::Server) {
            // With a client present, remote events and prompt signals cross between the VMs.
            s.server.bridge()?;
            s.client.bridge()?;
            let (body, logs) = s.client.start_player(
                d,
                if let Mode::Here(p) = mode {
                    Some(p)
                } else {
                    None
                },
            );
            s.body = body;
            s.log("Client", logs);
            if let Some(id) = body {
                if let Err(e) = s.server.set_character(id) {
                    s.output.push(("Server", Message::Error(e.to_string())));
                }
            }
        }
        let logs = s.server.start(d);
        s.log("Server", logs);
        s.output.push((
            "Studio",
            Message::Print(format!(
                "{} script(s) started",
                s.server.started + s.client.started
            )),
        ));
        Ok(s)
    }
    fn log(&mut self, ctx: &'static str, items: Vec<Message>) {
        self.output.extend(items.into_iter().map(|msg| (ctx, msg)));
    }
    /// Freeze or resume without accumulating paused time.
    pub fn pause(&mut self, value: bool) {
        self.paused = value;
    }
    /// Current pause state.
    pub fn paused(&self) -> bool {
        self.paused
    }
    /// Remote events the server scripts sent; only in [`Mode::Server`].
    pub fn take_server_remotes(&mut self) -> Vec<purna_script::Remote> {
        self.server.take_remotes()
    }
    /// Hand a validated client message to the server scripts.
    pub fn remote_from_client(
        &mut self,
        d: &mut DataModel,
        remote: InstanceId,
        player: InstanceId,
        args: &[Value],
    ) {
        let logs = self.server.remote_from_client(d, remote, player, args);
        self.log("Server", logs);
    }
    /// Current player's root collider.
    pub fn root(&self, d: &DataModel) -> Option<InstanceId> {
        d.child(self.body?, "HumanoidRootPart")
    }
    /// Advance a bounded number of fixed steps; consume mouse motion once.
    pub fn advance(&mut self, d: &mut DataModel, dt: f64, input: &Input<'_>) {
        self.frame_ms = [0.; 2];
        self.phase_ms = [0.; 9];
        if self.paused || !dt.is_finite() {
            return;
        }
        let budget = f64::from(purna_physics::MAX_SUBSTEPS) / f64::from(purna_physics::STEP_HZ);
        self.acc += dt.clamp(0., budget);
        for (a, b) in self.mouse.iter_mut().zip(input.mouse) {
            *a += b;
        }
        if self.acc < DT {
            self.client.sample_keys(&input.keys);
            if !self.networked {
                self.server.sample_keys(&input.keys);
            }
            return;
        }
        let frame_start = std::time::Instant::now();
        while self.acc >= DT {
            self.acc -= DT;
            self.ticks += 1;
            if let Err(e) = self
                .client
                .input(&input.keys, std::mem::take(&mut self.mouse))
            {
                self.output.push(("Client", Message::Error(e.to_string())));
            }
            let before = std::time::Instant::now();
            let logs = self.client.pre_simulation(d, DT as f32);
            self.log("Client", logs);
            self.phase_ms[5] += before.elapsed().as_secs_f64() * 1000.;
            let before = std::time::Instant::now();
            if !self.networked {
                if let Err(e) = self.server.input(&input.keys, [0.; 2]) {
                    self.output.push(("Server", Message::Error(e.to_string())));
                }
            }
            let logs = self.server.pre_simulation(d, DT as f32);
            self.log("Server", logs);
            self.phase_ms[6] += before.elapsed().as_secs_f64() * 1000.;
            let root = self.root(d);
            let h = self.body.and_then(|b| d.child(b, "Humanoid"));
            let prop = |key| h.and_then(|id| d.property(id, key));
            let flag = |key| prop(key) == Some(&Value::Bool(true));
            let dir = match prop("MoveDirection") {
                Some(Value::Vector3([x, _, z])) => [*x, *z],
                _ => [0.; 2],
            };
            self.physics.running = flag("Sprinting");
            self.physics.crouch = flag("Crouching");
            let jump = flag("Jump");
            let start = std::time::Instant::now();
            self.physics.report_contacts(
                self.server.listens_for_contacts() || self.client.listens_for_contacts(),
            );
            self.physics.advance(d, root, DT as f32, dir, jump);
            for (sum, t) in self.phase_ms.iter_mut().zip(self.physics.phase_ms) {
                *sum += t;
            }
            self.frame_ms[0] += start.elapsed().as_secs_f64() * 1000.;
            // The controller reads this to let a held Space keep swimming up.
            let swimming = self.physics.swimming();
            let humanoid = root
                .and_then(|r| d.parent(r))
                .and_then(|body| d.child(body, "Humanoid"));
            if let Some(h) = humanoid {
                let was = d
                    .attributes(h)
                    .is_ok_and(|a| a.get("Swimming") == Some(&Value::Bool(true)));
                if was != swimming {
                    let _ = d.set_attribute(h, "Swimming", Some(Value::Bool(swimming)));
                }
            }
            let before = std::time::Instant::now();
            let logs = self
                .server
                .post_with_physics(d, DT as f32, &mut self.physics);
            self.log("Server", logs);
            let logs = self
                .client
                .post_with_physics(d, DT as f32, &mut self.physics);
            self.log("Client", logs);
            self.phase_ms[7] += before.elapsed().as_secs_f64() * 1000.;
            let before = std::time::Instant::now();
            if !self.physics.events().is_empty() {
                let logs = self.server.contacts(d, self.physics.events());
                self.log("Server", logs);
                let logs = self.client.contacts(d, self.physics.events());
                self.log("Client", logs);
            }
            self.pump(d);
            self.phase_ms[8] += before.elapsed().as_secs_f64() * 1000.;
            if self.detector_tree != d.tree_revision() {
                if !d.only_part_appends_since(self.detector_tree) {
                    self.detectors = has_detectors(d);
                }
                self.detector_tree = d.tree_revision();
            }
        }
        self.frame_ms[1] = (frame_start.elapsed().as_secs_f64() * 1000. - self.frame_ms[0]).max(0.);
    }
    /// Moves queued remote events, invokes and signals between the server and client VMs.
    fn pump(&mut self, d: &mut DataModel) {
        for _ in 0..8 {
            let to_server =
                self.network
                    .outbound
                    .transfer(d, self.ticks, self.client.take_outbox(), true);
            let to_client = self.network.inbound.transfer(
                d,
                self.ticks,
                if self.networked {
                    vec![]
                } else {
                    self.server.take_outbox()
                },
                false,
            );
            if to_server.is_empty() && to_client.is_empty() {
                return;
            }
            let logs = self.server.deliver(d, &to_server);
            self.log("Server", logs);
            let logs = self.client.deliver(d, &to_client);
            self.log("Client", logs);
        }
    }
    /// Reports the part under the cursor to ClickDetectors (hover enter and leave).
    pub fn hover(&mut self, d: &mut DataModel, part: Option<InstanceId>) {
        let logs = self.client.hover(d, part);
        self.log("Client", logs);
        self.pump(d);
    }
    /// Left or right click on a part; ClickDetectors in range of the player fire.
    pub fn click(&mut self, d: &mut DataModel, part: InstanceId, right: bool) {
        let logs = self.client.click(d, part, right);
        self.log("Client", logs);
        self.pump(d);
    }
    /// A GUI signal from the host; `point` is passed for mouse signals.
    pub fn gui(&mut self, d: &mut DataModel, id: InstanceId, event: &str, point: Option<[f32; 2]>) {
        let logs = self.client.gui(d, id, event, point);
        self.log("Client", logs);
        self.pump(d);
    }
    /// The focused `TextBox`.
    pub fn focus(&self) -> Option<InstanceId> {
        self.client.focus()
    }
    pub fn set_focus(&mut self, d: &mut DataModel, id: Option<InstanceId>, enter: bool) {
        let logs = self.client.set_focus(d, id, enter);
        self.log("Client", logs);
        self.pump(d);
    }
    /// Viewport size used by `AbsoluteSize`.
    pub fn set_screen(&mut self, size: [f32; 2]) {
        self.client.set_screen(size);
        self.server.set_screen(size);
    }
    pub fn physics_steps(&self) -> u64 {
        self.physics.completed_steps
    }
    /// Fractional display sample; paused views use the exact committed pose.
    pub fn presentation(&self) -> impl Iterator<Item = (InstanceId, [f32; 3], [f32; 4])> + '_ {
        self.physics.presentation(if self.paused {
            1.
        } else {
            self.physics.display_fraction((self.acc / DT) as f32)
        })
    }
    /// Restore the pre-play scene and discard both VMs.
    pub fn stop(self, d: &mut DataModel) {
        *d = self.snapshot;
    }
}
#[cfg(test)]
fn clear_starter_script(d: &mut DataModel) {
    let scripts = d.service(purna_core::ClassName::ServerScriptService);
    for id in d.children(scripts).to_vec() {
        d.set_property(id, "Source", Value::Text(String::new()))
            .expect("starter script");
    }
}
#[test]
fn simulation_pause_and_restore() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = DataModel::new();
    // The starter script is C++; this test is about the simulation, not the compiler.
    clear_starter_script(&mut d);
    let before = d.to_purna()?;
    let mut s = Play::start(&mut d, Mode::Test)?;
    let root = s.root(&d).ok_or("missing root")?;
    let position = d.property(root, "Position").cloned();
    s.pause(true);
    s.advance(&mut d, 0.1, &Input::default());
    assert_eq!(s.ticks, 0);
    s.pause(false);
    for _ in 0..30 {
        s.advance(
            &mut d,
            1. / 60.,
            &Input {
                keys: vec!["W"],
                mouse: [0.; 2],
            },
        );
    }
    assert_eq!(s.ticks, 60);
    assert_eq!(s.physics.completed_steps, 120);
    assert_ne!(position.as_ref(), d.property(root, "Position"));
    assert!(
        !s.output.iter().any(|(_, m)| matches!(m, Message::Error(_))),
        "{:?}",
        s.output
    );
    s.stop(&mut d);
    assert_eq!(before, d.to_purna()?);
    Ok(())
}

#[test]
fn six_templates_boot_with_real_character() -> Result<(), Box<dyn std::error::Error>> {
    use purna_core::ClassName as C;
    for i in 0..6 {
        let mut d = purna_core::games::example(i)?;
        let mut game = Play::start(&mut d, Mode::Test)?;
        let root = game.root(&d).ok_or("missing root")?;
        let body = d.parent(root).ok_or("no body")?;
        for name in [
            "Head",
            "Humanoid",
            "LowerTorso",
            "UpperTorso",
            "LeftFoot",
            "RightHand",
            "Animate",
        ] {
            assert!(d.child(body, name).is_some(), "{name}");
        }
        game.advance(&mut d, 0.05, &Input::default());
        // The example games are C++ and need wasi-sdk (required in CI).
        let compiler = purna_script::find_wasi_sdk().is_some()
            || std::env::var_os("PURNA_REQUIRE_WASI").is_some();
        assert!(
            !compiler
                || !game
                    .output
                    .iter()
                    .any(|(_, m)| matches!(m, Message::Error(_))),
            "{i} {:?}",
            game.output
        );
        assert!(d.child(d.service(C::StarterGui), "HUD").is_some());
    }
    Ok(())
}
#[test]
fn native_controls_motion_camera_and_jump() -> Result<(), Box<dyn std::error::Error>> {
    use purna_core::ClassName as C;
    let mut d = DataModel::new();
    let mut game = Play::start(&mut d, Mode::Test)?;
    let id = game.root(&d).ok_or("root")?;
    let camera = d.child(d.service(C::Workspace), "Camera").ok_or("Camera")?;
    for _ in 0..6 {
        game.advance(&mut d, 0.05, &Input::default());
    }
    let p = |d: &DataModel, id| match d.property(id, "Position") {
        Some(Value::Vector3(p)) => *p,
        _ => [0.; 3],
    };
    let start = p(&d, id);
    let eye = p(&d, camera);
    game.advance(
        &mut d,
        0.1,
        &Input {
            keys: vec!["Up", "Space"],
            mouse: [20., 0.],
        },
    );
    let end = p(&d, id);
    assert!(end[2] < start[2] && end[1] > start[1], "{start:?} {end:?}");
    assert_ne!(eye, p(&d, camera));
    Ok(())
}

#[test]
fn remote_events_and_prompts_cross_the_server_client_boundary(
) -> Result<(), Box<dyn std::error::Error>> {
    use purna_core::ClassName as C;
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let remote = d.create(C::RemoteEvent, ws)?;
    d.set_name(remote, "Hello")?;
    let button = d.create(C::Part, ws)?;
    d.set_name(button, "Button")?;
    d.set_property(button, "Position", Value::Vector3([0., 3., 0.]))?;
    d.set_property(button, "Anchored", Value::Bool(true))?;
    d.create(C::ClickDetector, button)?;
    clear_starter_script(&mut d);
    let server = d.create(C::Script, d.service(C::ServerScriptService))?;
    d.set_property(
        server,
        "Source",
        Value::Text(
            r#"#include <Purna.hpp>
void Start(){
 auto ws=purna::workspace();
 ws.FindFirstChild("Hello").Connect("OnServerEvent",[](const Args& a){
   purna::Print("server heard "+a[1].str+" from "+a[0].As<Instance>().Name());
 });
 ws.FindFirstChild("Button").FindFirstChild("ClickDetector").Connect("MouseClick",[](Instance p){
   purna::Print("server click "+p.Name());
 });
}"#
            .into(),
        ),
    )?;
    let local = d.create(C::LocalScript, d.service(C::StarterGui))?;
    d.set_property(
        local,
        "Source",
        Value::Text(
            r#"#include <Purna.hpp>
void Start(){purna::workspace().FindFirstChild("Hello").Call("FireServer",{"hi"});}"#
                .into(),
        ),
    )?;
    let mut s = Play::start(&mut d, Mode::Test)?;
    assert!(s.detectors);
    for _ in 0..30 {
        s.advance(&mut d, 1. / 60., &Input::default());
    }
    s.click(&mut d, button, false);
    for _ in 0..30 {
        s.advance(&mut d, 1. / 60., &Input::default());
    }
    let printed: Vec<_> = s
        .output
        .iter()
        .filter_map(|(_, m)| match m {
            Message::Print(t) => Some(t.as_str()),
            Message::Error(e) => panic!("{e}"),
            _ => None,
        })
        .collect();
    assert!(
        printed.contains(&"server heard hi from Player"),
        "{printed:?}"
    );
    assert!(printed.contains(&"server click Player"), "{printed:?}");
    Ok(())
}

/// `cargo test --release -p purna_runtime play_cost -- --ignored --nocapture`
#[test]
#[ignore = "benchmark"]
fn play_cost() -> Result<(), Box<dyn std::error::Error>> {
    println!("| parts | kind | start ms | frame ms | RSS MB |");
    for count in [100, 1000, 10000] {
        for anchored in [true, false] {
            let mut d = DataModel::new();
            let ws = d.service(purna_core::ClassName::Workspace);
            for i in 0..count {
                let id = d.create(purna_core::ClassName::Part, ws)?;
                let p = [
                    (i % 100) as f32 * 6. - 300.,
                    8.,
                    (i / 100) as f32 * 6. - 300.,
                ];
                d.set_property(id, "Position", purna_core::Value::Vector3(p))?;
                d.set_property(id, "Anchored", purna_core::Value::Bool(anchored))?;
            }
            let start = std::time::Instant::now();
            let mut play = Play::start(&mut d, Mode::Run)?;
            let started = start.elapsed().as_secs_f64() * 1000.;
            let start = std::time::Instant::now();
            for _ in 0..30 {
                play.advance(&mut d, 1. / 60., &Input::default());
            }
            println!(
                "| {count} | {} | {started:.1} | {:.2} | {:.0} |",
                if anchored { "anchored" } else { "falling" },
                start.elapsed().as_secs_f64() * 1000. / 30.,
                resident_mb()
            );
        }
    }
    Ok(())
}
/// Resident memory of the test process; NaN where `/proc` is absent.
#[cfg(test)]
fn resident_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            let line = s.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
            line.trim().trim_end_matches(" kB").parse::<f64>().ok()
        })
        .map_or(f64::NAN, |kb| kb / 1024.)
}
#[cfg(test)]
mod example_tests;

#[test]
fn paused_play_clears_frame_timings() -> Result<(), Box<dyn std::error::Error>> {
    let mut m = DataModel::new();
    clear_starter_script(&mut m);
    let mut sim = Play::start(&mut m, Mode::Test)?;
    sim.advance(&mut m, 1. / 60., &Input::default());
    assert!(sim.frame_ms.iter().all(|ms| ms.is_finite() && *ms >= 0.));
    sim.paused = true;
    sim.advance(&mut m, 1. / 60., &Input::default());
    assert_eq!(sim.frame_ms, [0.; 2]);
    Ok(())
}

#[test]
fn camera_sequence_controls_position_and_lens_in_play() -> Result<(), Box<dyn std::error::Error>> {
    use purna_core::ClassName as C;
    let mut d = DataModel::new();
    clear_starter_script(&mut d);
    let cam = d.child(d.service(C::Workspace), "Camera").unwrap();
    d.set_property(cam, "ScriptControlled", Value::Bool(true))?;
    let seq = d.create(C::KeyframeSequence, cam)?;
    d.set_property(seq, "Looped", Value::Bool(false))?;
    for t in [0., 1.] {
        let key = d.create(C::Keyframe, seq)?;
        d.set_property(key, "Time", Value::Number(t))?;
        let pose = d.create(C::Pose, key)?;
        d.set_property(pose, "Vector", Value::Vector3([10. * t as f32, 5., 1.]))?;
        let lens = d.create(C::NumberPose, key)?;
        d.set_property(lens, "Channel", Value::Enum(3))?;
        d.set_property(lens, "Value", Value::Number(50. + 40. * t))?;
    }
    let mut d = DataModel::from_purna(&d.to_purna()?)?;
    let cam = d.child(d.service(C::Workspace), "Camera").unwrap();
    let mut sim = Play::start(&mut d, Mode::Test)?;
    for _ in 0..30 {
        sim.advance(&mut d, 1. / 60., &Input::default());
    }
    assert!(matches!(d.property(cam,"Position"),Some(Value::Vector3(v)) if (v[0]-5.).abs()<0.15));
    assert!(matches!(d.property(cam,"FieldOfView"),Some(Value::Number(v)) if (v-70.).abs()<0.6));
    Ok(())
}

#[test]
fn physics_rates_survive_roundtrip_without_changing_script_ticks(
) -> Result<(), Box<dyn std::error::Error>> {
    for hz in [60, 120, 240] {
        let mut model = DataModel::new();
        clear_starter_script(&mut model);
        let ws = model.service(purna_core::ClassName::Workspace);
        assert!(model
            .set_property(ws, "PhysicsHz", Value::Number(0.))
            .is_err());
        model.set_property(ws, "PhysicsHz", Value::Number(f64::from(hz)))?;
        let mut m = DataModel::from_purna(&model.to_purna()?)?;
        assert_eq!(m.physics_hz(), hz);
        let mut play = Play::start(&mut m, Mode::Run)?;
        for _ in 0..60 {
            play.advance(&mut m, 1. / 60., &Input::default());
        }
        assert_eq!(play.ticks, 120);
        assert_eq!(play.physics_steps(), u64::from(hz));
        play.stop(&mut m);
        assert_eq!(m.physics_hz(), hz);
    }
    Ok(())
}

#[test]
fn pixel_orchard_plays_with_input_and_restores_project() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = purna_core::templates::starter(5)?.model;
    let scene = d.to_purna()?;
    let mut play = Play::start(&mut d, Mode::Test)?;
    play.advance(&mut d, 1. / 60., &Input::default());
    assert!(!play.has_errors(), "{:?}", play.output);
    let frame = play.canvas().ok_or("no client canvas")?;
    assert!(frame.contains("orchard.csv\torchard.png"));
    assert!(frame.contains("BAHÇE"));
    play.advance(
        &mut d,
        1. / 60.,
        &Input {
            keys: vec!["E", "D"],
            ..Default::default()
        },
    );
    assert_ne!(play.canvas().unwrap(), frame);
    play.stop(&mut d);
    assert_eq!(scene, d.to_purna()?);
    Ok(())
}
