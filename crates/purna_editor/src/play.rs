use super::*;
use purna_renderer::{Camera, Vec3};
use purna_runtime::{Input, Mode, Play};
use purna_script::Message;
pub(super) struct Running {
    pub(super) sim: Play,
    camera: Camera,
    dirty: bool,
    selection: Option<InstanceId>,
    extra: Vec<InstanceId>,
    /// Left button held over the viewport (Tool activation).
    pointer_down: bool,
}
impl Editor {
    pub(super) fn control(&mut self, label: &str) -> Result<()> {
        match label {
            "Stop" => {
                if let Some(state) = self.play.take() {
                    state.sim.stop(&mut self.model);
                    self.session.dirty = state.dirty;
                    self.viewport.camera = state.camera;
                    self.selection = state.selection;
                    self.history.extra = state.extra;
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
                self.checkpoint();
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
                    camera,
                    dirty: self.session.dirty,
                    selection: self.selection,
                    extra: std::mem::take(&mut self.history.extra),
                    pointer_down: false,
                });
                self.selection = None;
            }
        }
        Ok(())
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
