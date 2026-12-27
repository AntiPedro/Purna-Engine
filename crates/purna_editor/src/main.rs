//! Purna Engine Studio native editor host.
mod assistant;
mod i18n;
use i18n::tr;
mod caption;
mod capture;
mod code;
mod gui_view;
mod icons;
mod interaction;
mod kit;
mod panels;
mod play;
mod ribbon;
mod session;
#[cfg(test)]
mod shot;
mod theme;
mod trace;
mod ui_designer;
mod viewport;
use egui::{Color32, Ui};
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use icons::icon;
use purna_core::{ClassName as C, Value};
use purna_core::{DataModel, InstanceId};
use purna_gfx::{wgpu, winit::event::WindowEvent, Client, Graphics, Result};
use session::{Pending, Session};
const FILE: &str = "game.purna";
#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
enum Panel {
    Scene,
    Explorer,
    Properties,
    Output,
    Assets,
    Assistant,
    #[serde(skip)]
    Script(InstanceId),
}
impl Panel {
    fn title(self) -> &'static str {
        match self {
            Self::Scene => "     game.purna",
            Self::Script(_) => "Script",
            Self::Explorer => "Explorer",
            Self::Properties => "Properties",
            Self::Output => "Output",
            Self::Assistant => "AI Assistant",
            Self::Assets => "Assets",
        }
    }
}
fn layout() -> DockState<Panel> {
    let mut dock = DockState::new(vec![Panel::Scene]);
    let tree = dock.main_surface_mut();
    let [left, right] = tree.split_right(NodeIndex::root(), 0.79, vec![Panel::Explorer]);
    tree.split_below(left, 0.74, vec![Panel::Output]);
    tree.split_below(right, 0.6, vec![Panel::Properties]);
    dock
}
type CompileWorker = std::thread::JoinHandle<std::result::Result<(), String>>;
#[derive(Default)]
struct Editor {
    caption: Option<caption::Command>,
    maximized: bool,
    assistant: assistant::Assistant,
    play: Option<play::Running>,
    full_play: bool,
    /// Background C++ build that Play is waiting for.
    compiling: Option<(CompileWorker, String)>,
    /// Last wasi-sdk install message copied to Output.
    sdk_shown: String,
    exporting: Option<std::thread::JoinHandle<std::result::Result<String, String>>>,
    history: interaction::History,
    designer: ui_designer::Designer,
    viewport: viewport::Viewport,
    session: Session,
    model: DataModel,
    selection: Option<InstanceId>,
    query: String,
    bar: ribbon::Bar,
    panes: panels::Panes,
    filter: String,
}
impl Editor {
    fn insert(&mut self, class: C) -> Result<()> {
        let parent = match class {
            C::Script => self.model.service(C::ServerScriptService),
            C::ModuleScript => self.model.service(C::ReplicatedStorage),
            C::LocalScript => self.model.service(C::StarterPlayer),
            C::ScreenGui => self.model.service(C::StarterGui),
            C::Team => self.model.service(C::Teams),
            C::UISizeConstraint | C::UITextSizeConstraint => self
                .selection
                .filter(|&id| self.model.class(id).is_some_and(|c| c.accepts_child(class)))
                .ok_or(
                    "Select a GUI object first. Text limits require a text label, button or box.",
                )?,
            C::BillboardGui | C::SurfaceGui => self
                .selection
                .filter(|id| {
                    self.model
                        .class(*id)
                        .is_some_and(|c| c.accepts_child(class))
                })
                .unwrap_or_else(|| self.model.service(C::StarterGui)),
            c if c.is_gui_object()
                || c.data_category() == Some("GUI")
                    && !matches!(c, C::BillboardGui | C::SurfaceGui) =>
            {
                if let Some(id) = self.selection.filter(|id| {
                    self.model
                        .class(*id)
                        .is_some_and(|c| c.accepts_child(class))
                }) {
                    id
                } else {
                    let gui = self.model.service(C::StarterGui);
                    if let Some(id) = self
                        .model
                        .children(gui)
                        .iter()
                        .copied()
                        .find(|&id| self.model.class(id) == Some(C::ScreenGui))
                    {
                        id
                    } else {
                        self.add(gui, C::ScreenGui)?;
                        self.selection.ok_or("GUI unavailable")?
                    }
                }
            }
            _ => self.model.service(C::Workspace),
        };
        self.add(parent, class)
    }
    /// Adds a 64 x 8 x 64 grass slab where the camera looks, or clears all voxels.
    fn edit_terrain(&mut self, clear: bool) -> Result<()> {
        let id = match purna_core::terrain::find(&self.model) {
            Some(id) => id,
            None => self
                .model
                .create(C::Terrain, self.model.service(C::Workspace))?,
        };
        let mut voxels = purna_core::terrain::read(&self.model, id);
        if clear {
            voxels = Default::default();
        } else {
            let camera = self.viewport.camera;
            let ahead = camera.eye + camera.forward() * 40.;
            voxels.fill_block(
                [ahead.x, 4., ahead.z],
                [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                [64., 8., 64.],
                Some(4),
            )?;
        }
        self.model
            .set_property(id, "Voxels", Value::Text(voxels.encode()))?;
        self.selection = Some(id);
        self.session.dirty = true;
        Ok(())
    }
    fn add(&mut self, parent: InstanceId, class: C) -> Result<()> {
        let names: std::collections::HashSet<_> = self
            .model
            .children(parent)
            .iter()
            .filter_map(|&id| self.model.name(id))
            .collect();
        let mut name = class.name().to_owned();
        let mut index = 2;
        while names.contains(name.as_str()) {
            name = format!("{}{index}", class.name());
            index += 1;
        }
        let id = self.model.create(class, parent)?;
        self.model.set_name(id, &name)?;
        self.viewport.camera.place(&mut self.model, id, None)?;
        self.show_new(id, parent);
        self.select(Some(id), false);
        self.session.dirty = true;
        Ok(())
    }
    fn frame(&mut self, ctx: &egui::Context, dock: &mut DockState<Panel>) {
        if self.play.is_none() {
            if !ctx.wants_keyboard_input() {
                self.shortcuts(ctx);
            }
            self.model.begin_edit();
            if !ctx.wants_keyboard_input() {
                if ctx.input(|i| i.key_pressed(egui::Key::F)) {
                    if let Some(id) = self.selection {
                        self.viewport.camera.frame(&self.model, id)
                    }
                }
                for (mods, key, label) in [
                    (egui::Modifiers::CTRL, egui::Key::D, "Duplicate"),
                    (egui::Modifiers::NONE, egui::Key::Delete, "Delete"),
                ] {
                    if ctx.input_mut(|i| i.consume_key(mods, key)) {
                        if let Err(err) = self.model_action(label) {
                            self.panes.error(err.to_string())
                        }
                    }
                }
            }
        }
        self.viewport.size = None;
        // Painted before any panel; the dock area is transparent: paint the chrome tone behind it.
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            ctx.screen_rect(),
            0.0,
            theme::pal().canvas,
        );
        if self.play.is_some() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F11)) {
                self.full_play = !self.full_play;
            }
            if self.full_play
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                self.full_play = false;
            }
            if self.full_play {
                self.simulate(ctx);
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| self.document(ui));
                return;
            }
        }
        if cfg!(windows) && !self.maximized {
            self.resize_edges(ctx);
        }
        self.menu(ctx, dock);
        self.simulate(ctx);
        self.sync_tabs(dock);
        let style = theme::dock_style(ctx.style().as_ref());
        DockArea::new(dock)
            .style(style)
            .show_add_buttons(true)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show(ctx, self);
        if self.panes.pending.is_some() {
            ctx.request_repaint()
        }
        if std::mem::take(&mut self.panes.add) {
            self.insert_at(
                self.selection
                    .unwrap_or_else(|| self.model.service(C::Workspace)),
                ctx.pointer_latest_pos().unwrap_or_default(),
            );
        }
        self.popup(ctx);
        self.poll_export(ctx);
        self.media_dialog(ctx);
        self.picker(ctx);
        self.confirm(ctx);
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.checkpoint();
            self.backup(false);
            if self.session.dirty && self.play.is_none() {
                ctx.request_repaint_after(std::time::Duration::from_secs(30));
            }
        }
    }
    fn sync_tabs(&mut self, dock: &mut DockState<Panel>) {
        let obsolete: Vec<_> = dock
            .iter_all_tabs()
            .filter_map(|(_, tab)| match tab {
                Panel::Script(id)
                    if self.panes.reset
                        || self.panes.keep.is_some_and(|keep| keep != *id)
                        || self.model.property(*id, "Source").is_none() =>
                {
                    Some(*tab)
                }
                _ => None,
            })
            .collect();
        for tab in obsolete {
            if let Some(pos) = dock.find_tab(&tab) {
                dock.remove_tab(pos);
            }
        }
        self.panes.reset = false;
        self.panes.keep = None;
        if let Some(id) = self
            .panes
            .pending
            .take()
            .filter(|&id| self.model.property(id, "Source").is_some())
        {
            let tab = Panel::Script(id);
            if dock.find_tab(&tab).is_none() {
                if let Some((s, n, _)) = dock.find_tab(&Panel::Scene) {
                    dock[s][n].append_tab(tab)
                }
            }
            if let Some(pos) = dock.find_tab(&tab) {
                dock.set_active_tab(pos);
                self.selection = Some(id)
            }
        }
    }
    fn result(&mut self, r: Result<()>) {
        if let Err(e) = r {
            self.panes.error(e.to_string())
        }
    }
}
impl TabViewer for Editor {
    type Tab = Panel;
    fn title(&mut self, t: &mut Panel) -> egui::WidgetText {
        if let Panel::Script(id) = t {
            return format!("<> {}", self.model.name(*id).unwrap_or("Script")).into();
        }
        if *t == Panel::Properties {
            if let Some((class, name)) = self
                .selection
                .and_then(|i| self.model.class(i).zip(self.model.name(i)))
            {
                let title = format!("{} - {} \"{}\"", tr("Properties"), class.name(), name);
                return if title.chars().count() > 32 {
                    format!("{}…", title.chars().take(31).collect::<String>()).into()
                } else {
                    title.into()
                };
            }
        }
        if *t == Panel::Scene {
            format!(
                "    {}{}",
                std::path::Path::new(self.filename())
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy(),
                if self.session.dirty { " *" } else { "" }
            )
            .into()
        } else {
            tr(t.title()).into()
        }
    }
    fn id(&mut self, t: &mut Panel) -> egui::Id {
        if let Panel::Script(id) = t {
            return egui::Id::new(("tab", *id));
        }
        egui::Id::new(t.title())
    }
    fn context_menu(
        &mut self,
        ui: &mut Ui,
        t: &mut Panel,
        _surface: egui_dock::SurfaceIndex,
        _node: NodeIndex,
    ) {
        if let Panel::Script(id) = *t {
            if ui.button("Close Others").clicked() {
                self.panes.keep = Some(id);
                self.panes.pending = Some(id);
                ui.close_menu();
            }
            if ui.button("Close All Scripts").clicked() {
                self.panes.reset = true;
                self.panes.pending = None;
                ui.close_menu();
            }
        }
    }
    fn on_tab_button(&mut self, t: &mut Panel, response: &egui::Response) {
        if *t == Panel::Properties {
            if let Some((class, name)) = self
                .selection
                .and_then(|id| self.model.class(id).zip(self.model.name(id)))
            {
                response
                    .clone()
                    .on_hover_text(format!("Properties - {} {name}", class.name()));
            }
        }
        if *t == Panel::Scene {
            let c = response.rect.left_center() + egui::vec2(13., 0.);
            let points = [(-5., 0.), (0., -5.), (5., 0.), (0., 5.)];
            response
                .ctx
                .layer_painter(response.layer_id)
                .with_clip_rect(response.rect)
                .add(egui::Shape::closed_line(
                    points
                        .into_iter()
                        .map(|(x, y)| c + egui::vec2(x, y))
                        .collect(),
                    egui::Stroke::new(1.2_f32, theme::pal().fg),
                ));
        }
        if response.clicked() {
            if let Panel::Script(id) = t {
                self.selection = Some(*id)
            }
        }
    }
    fn on_add(&mut self, _: egui_dock::SurfaceIndex, _: NodeIndex) {
        self.panes.add = true;
    }
    fn scroll_bars(&self, _: &Panel) -> [bool; 2] {
        [false, false]
    }
    fn closeable(&mut self, t: &mut Panel) -> bool {
        *t != Panel::Scene
    }
    fn ui(&mut self, ui: &mut Ui, t: &mut Panel) {
        match t {
            Panel::Scene => self.document(ui),
            Panel::Script(id) => code::editor(ui, self, *id),
            Panel::Explorer => self.explorer(ui),
            Panel::Properties => self.properties(ui),
            Panel::Output => self.output(ui),
            Panel::Assets => self.assets(ui),
            Panel::Assistant => self.assistant_ui(ui),
        }
    }
}
/// Optional release smoke check using the same native window, UI and GPU path as Studio.
#[derive(Default)]
struct FullscreenCheck {
    frame: u32,
}
impl FullscreenCheck {
    fn input(&self, raw: &mut egui::RawInput) {
        let key = match self.frame {
            3 | 11 | 15 => egui::Key::F11,
            7 => egui::Key::Escape,
            _ => return,
        };
        for pressed in [true, false] {
            raw.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    fn presented(&mut self, editor: &mut Editor, native: bool) -> Result<()> {
        if matches!(self.frame, 6 | 10 | 14 | 18) {
            let expected = matches!(self.frame, 6 | 14);
            if editor.full_play != expected
                || native != expected
                || editor.viewport.size.is_none()
                || editor.play.is_none()
            {
                return Err(format!("Fullscreen check failed at frame {}: expected {expected}, UI {}, window {native}",self.frame,editor.full_play).into());
            }
            eprintln!("Presented frame {} fullscreen={native}", self.frame);
        }
        if self.frame == 18 {
            editor.control("Stop")?;
            editor.session.exit = true;
        }
        self.frame += 1;
        Ok(())
    }
}
struct Studio {
    fullscreen_check: Option<FullscreenCheck>,
    fullscreen_applied: bool,
    trace: trace::Trace,
    input: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    editor: Editor,
    dock: DockState<Panel>,
}
impl Client for Studio {
    const NATIVE_TITLE: bool = !cfg!(windows);
    fn request_close(&mut self) -> bool {
        self.editor.full_play = false;
        if self.editor.session.dirty {
            self.editor.session.pending = Some(Pending::Close);
            false
        } else {
            true
        }
    }
    fn finished(&self) -> bool {
        self.editor.session.exit
    }
    fn init(g: &Graphics) -> Result<Self> {
        let logo =
            image::load_from_memory(include_bytes!("../../../assets/brand/logo.png"))?.into_rgba8();
        let (w, h) = logo.dimensions();
        g.window
            .set_window_icon(Some(purna_gfx::winit::window::Icon::from_rgba(
                logo.into_raw(),
                w,
                h,
            )?));
        i18n::restore();
        theme::restore();
        let ctx = egui::Context::default();
        theme::apply(&ctx, theme::is_light());
        let window = g.window.clone();
        // Delayed egui requests (including autosave) must not turn an idle
        // viewport into an uncapped redraw loop.
        let (tx, rx) = std::sync::mpsc::channel::<std::time::Instant>();
        let wake = std::sync::Arc::downgrade(&window);
        std::thread::spawn(move || {
            while let Ok(mut due) = rx.recv() {
                while let Ok(next) =
                    rx.recv_timeout(due.saturating_duration_since(std::time::Instant::now()))
                {
                    due = due.min(next);
                }
                let Some(window) = wake.upgrade() else {
                    break;
                };
                window.request_redraw();
            }
        });
        ctx.set_request_repaint_callback(move |request| {
            if request.delay.is_zero() {
                window.request_redraw();
            } else if let Some(due) = std::time::Instant::now().checked_add(request.delay) {
                let _ = tx.send(due);
            }
        });
        let mut renderer = egui_wgpu::Renderer::new(&g.device, g.format(), None, 1, false);
        let mut viewport = viewport::Viewport::new(&g.device, &mut renderer);
        if let Some((scene, _)) = &mut viewport.scene {
            scene.stream_textures();
        }
        let trace = trace::Trace::from_args()?;
        let model = match &trace.scene {
            Some(path) => DataModel::from_purna(&std::fs::read_to_string(path)?)?,
            None => DataModel::new(),
        };
        let mut editor = Editor {
            viewport,
            model,
            ..Default::default()
        };
        editor.session.recovery = Some(session::Recovery::new());
        if let Some(path) = &trace.scene {
            editor.session.file = path.clone();
        }
        let fullscreen_check = if std::env::args().nth(1).as_deref() == Some("--verify-fullscreen")
        {
            editor.control("Play")?;
            while editor.compiling.is_some() {
                std::thread::sleep(std::time::Duration::from_millis(20));
                editor.poll_compile()?;
            }
            Some(FullscreenCheck::default())
        } else {
            None
        };
        Ok(Self {
            fullscreen_check,
            fullscreen_applied: false,
            trace,
            input: egui_winit::State::new(
                ctx,
                egui::ViewportId::ROOT,
                g.window.as_ref(),
                Some(g.window.scale_factor() as f32),
                None,
                None,
            ),
            renderer,
            editor,
            dock: session::restore(),
        })
    }
    fn event(&mut self, g: &Graphics, e: &WindowEvent) {
        if self.input.on_window_event(&g.window, e).repaint {
            g.window.request_redraw()
        }
    }
    fn presented(&mut self, g: &Graphics, times: [std::time::Instant; 4]) -> Result<()> {
        if let Some(cmd) = self.editor.caption.take() {
            caption::apply(&g.window, cmd);
        }
        // Never change the native client area while a surface frame is in use.
        // Windows can resize immediately, before the Resized event reaches the host.
        if self.fullscreen_applied != self.editor.full_play {
            self.fullscreen_applied = self.editor.full_play;
            use purna_gfx::winit::window::Fullscreen;
            g.window.set_fullscreen(
                self.editor
                    .full_play
                    .then(|| Fullscreen::Borderless(g.window.current_monitor())),
            );
            g.window.request_redraw();
        }
        if let Some(check) = &mut self.fullscreen_check {
            check.presented(&mut self.editor, g.window.fullscreen().is_some())?;
            g.window.request_redraw();
        }
        let v = &mut self.editor.viewport;
        let gpu = v.metrics().and_then(|scene| scene.gpu_ms);
        let cpu = v.metrics().map(|scene| scene.cpu_ms);
        v.timing = self.trace.record(times, gpu, cpu)?;
        let [start, acquired, drawn, end] = times;
        v.frame_breakdown = [
            (acquired - start).as_secs_f64() * 1000.,
            self.trace.ui_ms,
            self.trace.scene_ms,
            (end - drawn).as_secs_f64() * 1000.,
        ];
        if v.stats && v.profile {
            if let Some((_, ms)) = v.timing {
                if v.samples.len() == 120 {
                    v.samples.pop_front();
                }
                v.samples.push_back(ms);
            }
        } else {
            v.samples.clear();
        }
        if self.trace.remaining > 0 {
            g.window.request_redraw()
        }
        Ok(())
    }
    fn draw(&mut self, g: &Graphics, target: &wgpu::TextureView) -> Result<()> {
        let start = std::time::Instant::now();
        self.editor.maximized = g.window.is_maximized();
        let mut raw = self.input.take_egui_input(&g.window);
        raw.events.retain(|event| {
            !matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::F11,
                    repeat: true,
                    ..
                }
            )
        });
        if let Some(check) = &self.fullscreen_check {
            check.input(&mut raw);
        }
        let ctx = self.input.egui_ctx().clone();
        let out = ctx.run(raw, |ctx| {
            self.editor.frame(ctx, &mut self.dock);
        });
        self.trace.ui_ms = start.elapsed().as_secs_f64() * 1000.;
        let scene = std::time::Instant::now();
        self.editor
            .render_scene(&g.device, &g.queue, &mut self.renderer)?;
        self.trace.scene_ms = scene.elapsed().as_secs_f64() * 1000.;
        self.input
            .handle_platform_output(&g.window, out.platform_output);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: g.surface_size(),
            pixels_per_point: out.pixels_per_point,
        };
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        for (id, data) in &out.textures_delta.set {
            self.renderer.update_texture(&g.device, &g.queue, *id, data)
        }
        let mut encoder = g.device.create_command_encoder(&Default::default());
        let cmds = self
            .renderer
            .update_buffers(&g.device, &g.queue, &mut encoder, &jobs, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.renderer
                .render(&mut pass.forget_lifetime(), &jobs, &screen);
        }
        let commands = cmds.into_iter().chain([encoder.finish()]);
        let submit = std::time::Instant::now();
        g.queue.submit(commands);
        self.trace.submit_ms = submit.elapsed().as_secs_f64() * 1000.;
        for id in out.textures_delta.free {
            self.renderer.free_texture(&id)
        }
        Ok(())
    }
}
fn main() -> Result<()> {
    session::install_panic_log();
    let mut args = std::env::args().skip(1);
    let cmd = args.next();
    if cmd.as_deref() == Some("--prepare-spawn") {
        return capture::prepare_spawn();
    }
    if cmd.as_deref() == Some("--verify-play") {
        return play::verify_release();
    }
    if cmd.as_deref() == Some("--bench") {
        let case = args.next();
        if case.as_deref() == Some("--spawn") {
            return capture::spawn_probe();
        }
        if case.as_deref() == Some("--catch-up") {
            return capture::catch_up();
        }
        if case.as_deref() == Some("--cpu") {
            purna_renderer::bench_sync()?;
            return Ok(());
        }
        return capture::benchmark();
    }
    if cmd.as_deref() == Some("--screenshot") {
        return capture::save(
            &args.next().ok_or("Expected PNG path")?,
            args.next().as_deref().unwrap_or("home"),
        );
    }
    // First launch: fetch the pinned C++ toolchain in the background so Play finds it ready.
    purna_script::allow_sdk_download();
    if purna_script::sdk_download_allowed() && purna_script::find_wasi_sdk().is_none() {
        std::thread::spawn(|| {
            // Progress and failures are recorded in `sdk_status` and shown in Output.
            let _ = purna_script::ensure_wasi_sdk();
        });
    }
    purna_gfx::run::<Studio>("Purna Engine Studio")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fullscreen_shortcuts_alternate_and_leave_play_running() -> Result<()> {
        let mut e = Editor::default();
        if purna_script::find_wasi_sdk().is_none() {
            assert!(std::env::var_os("PURNA_REQUIRE_WASI").is_none());
            return Ok(());
        }
        e.control("Play")?;
        while e.compiling.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(20));
            e.poll_compile()?;
        }
        let mut dock = layout();
        let ctx = egui::Context::default();
        theme::apply(&ctx, theme::is_light());
        for (frame, expected) in [(3, true), (7, false), (11, true), (15, false)] {
            let mut raw = egui::RawInput::default();
            FullscreenCheck { frame }.input(&mut raw);
            let _ = ctx.run(raw, |ctx| e.frame(ctx, &mut dock));
            assert_eq!(e.full_play, expected);
            assert!(e.play.is_some());
        }
        e.control("Stop")?;
        assert!(!e.full_play);
        Ok(())
    }
    #[test]
    fn inserted_parts_are_unique_and_selected() -> Result<()> {
        let mut editor = Editor::default();
        let workspace = editor.model.service(C::Workspace);
        editor.insert(C::Part)?;
        let first = editor.selection.ok_or("Nothing selected")?;
        editor.insert(C::Part)?;
        assert_eq!(editor.model.name(first), Some("Part"));
        let (a, h) = purna_renderer::bounds(&editor.model, first).ok_or("bounds")?;
        let (b, _) = purna_renderer::bounds(&editor.model, editor.selection.ok_or("selection")?)
            .ok_or("bounds")?;
        assert_eq!(h.to_array(), [2., 0.5, 1.]);
        assert_eq!(b, a + purna_renderer::Vec3::Y);
        assert_ne!(editor.selection, Some(first));
        assert_eq!(editor.model.child(workspace, "Part2"), editor.selection);
        Ok(())
    }
    #[test]
    fn cpp_script_is_inserted_saved_and_played() -> Result<()> {
        let mut editor = Editor::default();
        let parent = editor.model.service(C::ServerScriptService);
        editor.add_cpp_script(parent)?;
        editor.add_cpp_script(parent)?;
        let id = editor.selection.ok_or("script missing")?;
        assert_eq!(editor.model.name(id), Some("CppScript2"));
        let source = Value::Text(purna_script::CPP_TEMPLATE.into());
        assert_eq!(editor.model.property(id, "Source"), Some(&source));
        let restored = DataModel::from_purna(&editor.model.to_purna()?)?;
        let again = restored.child(parent, "CppScript2").ok_or("not saved")?;
        assert_eq!(restored.property(again, "Source"), Some(&source));
        assert!(purna_script::is_cpp(purna_script::CPP_TEMPLATE));
        assert!(purna_script::syntax_error("CppScript", purna_script::CPP_TEMPLATE).is_none());
        if purna_script::find_wasi_sdk().is_none() {
            assert!(
                std::env::var_os("PURNA_REQUIRE_WASI").is_none(),
                "PURNA_REQUIRE_WASI is set but wasi-sdk was not found"
            );
            return Ok(());
        }
        {
            let mut model = restored;
            let play = purna_runtime::Play::start(&mut model, purna_runtime::Mode::Run)?;
            assert!(!play.has_errors());
            let part = model.child(model.service(C::Workspace), "CppPart");
            assert!(part.is_some(), "C++ Start() should have created CppPart");
        }
        // Play from the editor builds in the background and starts when the build is done.
        {
            // Distinguish the newly compiled script from the unmodified first template.
            editor.model.set_property(
                id,
                "Source",
                Value::Text(format!(
                    "{}\n// {:?}",
                    purna_script::CPP_TEMPLATE.replace("CppPart", "MovingPart"),
                    std::time::Instant::now()
                )),
            )?;
            editor.model = DataModel::from_purna(&editor.model.to_purna()?)?;
            let workspace = editor.model.service(C::Workspace);
            assert!(editor.model.child(workspace, "MovingPart").is_none());
            editor.control("Play")?;
            assert!(editor.play.is_none() && editor.compiling.is_some());
            while editor.compiling.is_some() {
                std::thread::sleep(std::time::Duration::from_millis(20));
                editor.poll_compile()?;
            }
            let play = &mut editor.play.as_mut().ok_or("Play did not start")?.sim;
            let part = editor
                .model
                .child(workspace, "MovingPart")
                .ok_or("Start did not create MovingPart")?;
            assert_eq!(
                editor.model.property(part, "Position"),
                Some(&Value::Vector3([0., 8., 0.]))
            );
            play.advance(&mut editor.model, 1. / 60., &Default::default());
            assert!(!play.has_errors());
            assert!(
                matches!(editor.model.property(part, "Position"), Some(Value::Vector3([x, _, _])) if *x > 0.),
                "C++ Update should move MovingPart"
            );
            editor.control("Stop")?;
            assert!(editor.model.child(workspace, "MovingPart").is_none());
            assert!(editor.model.child(workspace, "CppPart").is_none());
        }
        Ok(())
    }
    #[test]
    fn edited_module_rebuilds_after_save_and_play() -> Result<()> {
        let mut editor = Editor::default();
        let shared = editor.model.service(C::ReplicatedStorage);
        editor.add(shared, C::ModuleScript)?;
        let module = editor.selection.ok_or("ModuleScript missing")?;
        editor.model.set_name(module, "Settings")?;
        editor.add_cpp_script(editor.model.service(C::ServerScriptService))?;
        let script = editor.selection.ok_or("Script missing")?;
        editor.model.set_property(
            script,
            "Source",
            Value::Text(
                r#"#include <Purna.hpp>
#include "ReplicatedStorage.Settings"
void Start() { purna::workspace().Call("SetAttribute", {"score", score}); }"#
                    .into(),
            ),
        )?;
        for score in [7, 42] {
            let module = editor
                .model
                .resolve_path("ReplicatedStorage.Settings")
                .ok_or("settings missing")?;
            editor.model.set_property(
                module,
                "Source",
                Value::Text(format!("constexpr int score = {score};")),
            )?;
            editor.model = DataModel::from_purna(&editor.model.to_purna()?)?;
            editor.control("Play")?;
            while editor.compiling.is_some() {
                std::thread::sleep(std::time::Duration::from_millis(20));
                editor.poll_compile()?;
            }
            assert!(!editor.play.as_ref().ok_or("no Play")?.sim.has_errors());
            let ws = editor.model.service(C::Workspace);
            assert_eq!(
                editor.model.attributes(ws)?.get("score"),
                Some(&Value::Number(score.into()))
            );
            editor.control("Stop")?;
            assert!(!editor.model.attributes(ws)?.contains_key("score"));
        }
        Ok(())
    }
    #[test]
    fn nested_folders_survive_project_roundtrip() -> Result<()> {
        let mut editor = Editor::default();
        editor.insert(C::Model)?;
        let parent = editor.selection.ok_or("Model missing")?;
        editor.model.create(C::Folder, parent)?;
        let restored = DataModel::from_purna(&editor.model.to_purna()?)?;
        let parent = restored
            .child(restored.service(C::Workspace), "Model")
            .ok_or("Model not restored")?;
        assert!(restored.child(parent, "Folder").is_some());
        Ok(())
    }
    #[test]
    fn initial_dock_has_all_panels() {
        let dock = layout();
        for panel in [
            Panel::Scene,
            Panel::Explorer,
            Panel::Properties,
            Panel::Output,
        ] {
            assert!(dock.find_tab(&panel).is_some())
        }
    }
}

#[test]
fn insert_constraints_on_selected_label() -> Result<()> {
    let mut e = Editor::default();
    e.insert(C::TextLabel)?;
    let label = e.selection;
    for class in [C::UISizeConstraint, C::UITextSizeConstraint] {
        e.selection = label;
        e.insert(class)?;
        assert_eq!(e.model.parent(e.selection.unwrap()), label);
    }
    Ok(())
}
