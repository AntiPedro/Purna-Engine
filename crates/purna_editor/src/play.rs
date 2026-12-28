use super::*;
use purna_renderer::{Camera, Vec3};
use purna_runtime::{Input, Mode, Play};
use purna_script::Message;
pub(super) struct Running {
    pub(super) sim: Play,
    audio: purna_runtime::audio::Audio,
    pub(super) root: std::path::PathBuf,
    pub(super) canvas: purna_hud::Canvas,
    pub(super) edits: std::collections::BTreeMap<InstanceId, String>,
    camera: Camera,
    dirty: bool,
    selection: Option<InstanceId>,
    extra: Vec<InstanceId>,
    /// Left button held over the viewport (Tool activation).
    pub(super) pointer_down: bool,
    pub(super) pad: Vec<&'static str>,
    pub(super) fingers: Vec<(egui::TouchId, egui::Pos2)>,
    /// Hover and press state of the game GUI.
    pub(super) gui: purna_hud::Pointer,
    /// TextBox whose native field already has egui focus.
    pub(super) editing: Option<InstanceId>,
}
impl Editor {
    pub(super) fn save_and_replay(&mut self) -> Result<()> {
        self.control("Stop")?;
        self.save()?;
        self.control("Play")
    }
    pub(super) fn control(&mut self, label: &str) -> Result<()> {
        match label {
            "Stop" => {
                self.full_play = false;
                self.compiling = None;
                if let Some(state) = self.play.take() {
                    state.sim.stop(&mut self.model);
                    self.session.dirty = state.dirty;
                    self.viewport.camera = state.camera;
                    self.selection = state.selection;
                    self.history.extra = state.extra;
                    if !state.edits.is_empty() {
                        self.model.begin_edit();
                        for (id, source) in state.edits {
                            if let Err(err) =
                                self.model.set_property(id, "Source", Value::Text(source))
                            {
                                self.panes.error(err.to_string());
                            } else {
                                self.session.dirty = true;
                            }
                        }
                        self.checkpoint();
                    }
                    self.panes.info("Play stopped");
                }
            }
            "Pause" => {
                if let Some(state) = &mut self.play {
                    state.sim.pause(!state.sim.paused())
                }
            }
            _ => {
                if let Some(state) = &mut self.play {
                    state.sim.pause(false);
                    return Ok(());
                }
                if self.compile_first(label)? {
                    return Ok(());
                }
                for id in std::mem::take(&mut self.panes.previews) {
                    for key in ["AnimationLayers", "AnimationIK"] {
                        // The part may have been deleted since it was previewed.
                        let _ = self.model.set_property(id, key, Value::Text(String::new()));
                    }
                }
                self.checkpoint();
                self.backup(true);
                let camera = self.viewport.camera;
                let mode = match self.bar.mode {
                    "Run" => Mode::Run,
                    "Play Here" => {
                        let t =
                            purna_renderer::pick(&self.model, camera.eye, camera.forward(), None)
                                .map_or(15., |(_, t)| t);
                        Mode::Here((camera.eye + camera.forward() * t + Vec3::Y * 2.1).to_array())
                    }
                    _ => Mode::Test,
                };
                self.assistant.cancel();
                let sim = Play::start(&mut self.model, mode)?;
                self.play = Some(Running {
                    sim,
                    audio: Default::default(),
                    canvas: Default::default(),
                    edits: Default::default(),
                    root: std::path::Path::new(self.filename())
                        .parent()
                        .unwrap_or(std::path::Path::new("."))
                        .to_owned(),
                    camera,
                    dirty: self.session.dirty,
                    selection: self.selection,
                    extra: std::mem::take(&mut self.history.extra),
                    pointer_down: false,
                    pad: vec![],
                    fingers: vec![],
                    gui: Default::default(),
                    editing: None,
                });
                self.selection = None;
            }
        }
        Ok(())
    }
    /// Start a background build when a C++ script has no module yet. Play resumes from
    /// [`Self::poll_compile`], so the UI never waits for clang.
    fn compile_first(&mut self, label: &str) -> Result<bool> {
        if self.compiling.is_some() {
            return Ok(true);
        }
        let mut sources = purna_script::Runtime::play_sources(&self.model, self.bar.mode == "Run")?;
        for (name, source) in &sources {
            if let Some(error) = purna_script::cached_cpp_error(name, source) {
                return Err(format!(
                    "Play stopped. Fix {name} in Script, then press Play again.\n{error}"
                )
                .into());
            }
        }
        sources.retain(|(_, source)| !purna_script::is_cpp_ready(source));
        if sources.is_empty()
            || (purna_script::find_wasi_sdk().is_none() && !purna_script::sdk_download_allowed())
        {
            return Ok(false);
        }
        self.panes
            .info(&format!("Compiling {} C++ script(s)…", sources.len()));
        let worker = std::thread::spawn(move || {
            for (name, source) in sources {
                purna_script::compile_cpp(&name, &source)
                    .map_err(|e| format!("Play stopped. Check {name} in Script and retry.\n{e}"))?;
            }
            Ok(())
        });
        self.compiling = Some((worker, label.to_owned()));
        Ok(true)
    }
    pub(super) fn poll_compile(&mut self) -> Result<()> {
        if !self.compiling.as_ref().is_some_and(|c| c.0.is_finished()) {
            return Ok(());
        }
        let Some((worker, label)) = self.compiling.take() else {
            return Ok(());
        };
        worker.join().map_err(|_| "C++ build thread failed")??;
        // Without an SDK, restarting Play would only start the same download again.
        if purna_script::find_wasi_sdk().is_none() {
            return Err(purna_script::sdk_status().into());
        }
        self.control(&label)
    }
    /// ClickDetectors: hover and click under the cursor while the scene is playing.
    pub(super) fn play_pointer(&mut self, rect: egui::Rect, r: &egui::Response) {
        if let Some(state) = self.play.as_mut() {
            state.pointer_down =
                r.is_pointer_button_down_on() && r.ctx.input(|i| i.pointer.primary_down());
        }
        if !self.play.as_ref().is_some_and(|p| p.sim.detectors) {
            return;
        }
        let cam = self.viewport.camera;
        let vp = cam.matrix(rect.aspect_ratio());
        let part = r.hover_pos().and_then(|p| {
            let xy = (p - rect.center()) / rect.size() * 2.;
            let dir =
                (vp.inverse().project_point3(Vec3::new(xy.x, -xy.y, 0.5)) - cam.eye).normalize();
            self.viewport
                .pick(&self.model, cam.eye, dir)
                .map(|(id, _)| id)
        });
        let (left, right) = (r.clicked(), r.secondary_clicked());
        let Some(state) = self.play.as_mut() else {
            return;
        };
        state.sim.hover(&mut self.model, part);
        if let Some(id) = part.filter(|_| left || right) {
            state.sim.click(&mut self.model, id, right);
        }
    }
    pub(super) fn simulate(&mut self, ctx: &egui::Context) {
        let sdk = purna_script::sdk_status();
        if sdk != self.sdk_shown {
            self.panes.info(&sdk);
            self.sdk_shown = sdk;
        }
        if purna_script::sdk_download_allowed() && purna_script::find_wasi_sdk().is_none() {
            // Keep progress moving while nothing else asks for a repaint.
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        if self.compiling.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            if let Err(e) = self.poll_compile() {
                self.panes.error(e.to_string());
            }
        }
        let Some(state) = self.play.as_mut() else {
            return;
        };
        ctx.request_repaint();
        let mut input = Input::default();
        // Left button held over the viewport activates the equipped Tool.
        let mouse_down = state.pointer_down;
        if !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                use egui::Key::*;
                for (key, name) in [
                    (W, "W"),
                    (A, "A"),
                    (S, "S"),
                    (D, "D"),
                    (ArrowUp, "Up"),
                    (ArrowDown, "Down"),
                    (ArrowLeft, "Left"),
                    (ArrowRight, "Right"),
                    (Space, "Space"),
                    (E, "E"),
                    (B, "B"),
                    (C, "C"),
                    (G, "G"),
                    (H, "H"),
                    (I, "I"),
                    (J, "J"),
                    (K, "K"),
                    (L, "L"),
                    (M, "M"),
                    (N, "N"),
                    (O, "O"),
                    (P, "P"),
                    (Q, "Q"),
                    (T, "T"),
                    (U, "U"),
                    (V, "V"),
                    (X, "X"),
                    (Y, "Y"),
                    (Z, "Z"),
                    (Num0, "0"),
                    (Enter, "Enter"),
                    (Tab, "Tab"),
                    (F, "F"),
                    (R, "R"),
                    (Num1, "1"),
                    (Num2, "2"),
                    (Num3, "3"),
                    (Num4, "4"),
                    (Num5, "5"),
                    (Num6, "6"),
                    (Num7, "7"),
                    (Num8, "8"),
                    (Num9, "9"),
                    (Backspace, "Backspace"),
                ] {
                    if i.key_down(key) {
                        input.keys.push(name)
                    }
                }
                if i.modifiers.shift {
                    input.keys.push("LeftShift")
                }
                if i.modifiers.ctrl {
                    input.keys.push("LeftControl")
                }
                for key in &state.pad {
                    if !input.keys.contains(key) {
                        input.keys.push(*key);
                    }
                }
                if mouse_down {
                    input.keys.push("MouseButton1")
                }
                if i.pointer.secondary_down() {
                    input.mouse = [i.pointer.delta().x, i.pointer.delta().y];
                }
            });
        }
        state
            .sim
            .advance(&mut self.model, ctx.input(|i| i.stable_dt) as f64, &input);
        state
            .audio
            .set_listener(self.viewport.camera.eye.to_array());
        state.audio.sync_in(
            &self.model,
            &state.root,
            self.session.assets,
            state.sim.paused(),
        );
        for msg in state.audio.take_warnings() {
            self.panes.push("Audio", 2, msg);
        }
        for (context, msg) in state.sim.output.drain(..) {
            let (level, text) = match msg {
                Message::Print(t) => (1, t),
                Message::Warn(t) => (2, t),
                Message::Error(t) => (3, t),
            };
            self.panes.push(context, level, text);
        }
        if state.sim.root(&self.model).is_some() {
            self.viewport.camera.follow(&self.model);
        }
    }
}

/// Exercise the packaged main thread, including the built-in C++ Animate script.
/// A test harness thread and the unoptimized interpreter have different stack behavior.
pub(super) fn verify_release() -> Result<()> {
    use purna_core::templates::Template;
    if purna_script::find_wasi_sdk().is_none() {
        return Err("Play verification requires wasi-sdk".into());
    }
    for template in [Template::Empty, Template::Baseplate] {
        let mut editor = Editor {
            model: template.instantiate()?,
            ..Default::default()
        };
        let original = editor.model.to_purna()?;
        let workspace = editor.model.service(C::Workspace);
        editor.selection = Some(workspace);
        for pass in 1..=2 {
            eprintln!("Verifying {template:?} Play pass {pass}");
            editor.control("Play")?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
            while editor.compiling.is_some() {
                if std::time::Instant::now() >= deadline {
                    return Err("Play build timed out".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
                editor.poll_compile()?;
            }
            let sim = &mut editor.play.as_mut().ok_or("Play did not start")?.sim;
            if sim.root(&editor.model).is_none() {
                return Err(format!("Missing character: {:?}", sim.output).into());
            }
            for _ in 0..60 {
                sim.advance(
                    &mut editor.model,
                    1. / 60.,
                    &Input {
                        keys: vec!["W"],
                        mouse: [0.; 2],
                    },
                );
            }
            if sim.ticks == 0 || sim.has_errors() {
                return Err(format!("Simulation failed: {:?}", sim.output).into());
            }
            let ticks = sim.ticks;
            editor.control("Pause")?;
            let sim = &mut editor.play.as_mut().ok_or("Missing paused session")?.sim;
            sim.advance(&mut editor.model, 1. / 60., &Input::default());
            if sim.ticks != ticks {
                return Err("Pause advanced simulation".into());
            }
            editor.control("Play")?;
            let sim = &mut editor.play.as_mut().ok_or("Missing resumed session")?.sim;
            sim.advance(&mut editor.model, 1. / 60., &Input::default());
            if sim.ticks <= ticks || sim.has_errors() {
                return Err("Resume failed".into());
            }
            editor.control("Stop")?;
            if editor.play.is_some()
                || editor.selection != Some(workspace)
                || editor.model.to_purna()? != original
            {
                return Err("Stop did not restore the original scene and selection".into());
            }
        }
    }
    Ok(())
}

#[test]
fn invalid_cpp_does_not_leave_play_running() -> Result<()> {
    if purna_script::find_wasi_sdk().is_none() {
        return Ok(());
    }
    let mut e = Editor::default();
    e.add_cpp_script(e.model.service(C::ServerScriptService))?;
    e.model.set_property(
        e.selection.unwrap(),
        "Source",
        Value::Text(format!(
            "{}\n#error invalid_game",
            purna_script::CPP_TEMPLATE
        )),
    )?;
    let mut result = e.control("Play");
    while e.compiling.is_some() && result.is_ok() {
        std::thread::sleep(std::time::Duration::from_millis(10));
        result = e.poll_compile();
    }
    assert!(result.unwrap_err().to_string().contains("invalid_game"));
    assert!(e.play.is_none());
    Ok(())
}

#[test]
fn stop_exits_fullscreen_even_during_startup() -> Result<()> {
    let mut editor = Editor {
        full_play: true,
        ..Default::default()
    };
    editor.control("Stop")?;
    assert!(!editor.full_play);
    Ok(())
}

#[test]
fn replay_persists_only_author_edits() -> Result<()> {
    if purna_script::find_wasi_sdk().is_none() {
        return Ok(());
    }
    let mut e = Editor::default();
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("play.purna");
    e.session.file = file.to_string_lossy().into_owned();
    e.bar.mode = "Run";
    e.add_cpp_script(e.model.service(C::ServerScriptService))?;
    let id = e.selection.unwrap();
    e.control("Play")?;
    while e.compiling.is_some() {
        std::thread::sleep(std::time::Duration::from_millis(10));
        e.poll_compile()?;
    }
    let ws = e.model.service(C::Workspace);
    let temp = e.model.create(C::Part, ws)?;
    e.model.set_name(temp, "Transient")?;
    let source = "#include <Purna.hpp>\nvoid Start(){purna::Print(\"saved-again\");}";
    e.play.as_mut().unwrap().edits.insert(id, source.into());
    e.save_and_replay()?;
    while e.compiling.is_some() {
        std::thread::sleep(std::time::Duration::from_millis(10));
        e.poll_compile()?;
    }
    assert!(e
        .play
        .as_ref()
        .unwrap()
        .sim
        .output
        .iter()
        .any(|(_, line)| matches!(line,Message::Print(s) if s=="saved-again")));
    e.control("Stop")?;
    let restored = DataModel::from_purna(&std::fs::read_to_string(file)?)?;
    assert!(restored.child(ws, "Transient").is_none());
    assert!(restored.to_purna()?.contains("saved-again"));
    Ok(())
}
