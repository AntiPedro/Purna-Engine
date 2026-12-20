//! Editor layout: menu bar, ribbon, dock area, status bar.

use bevy::{
    camera::Viewport,
    camera_controller::free_camera::FreeCameraState,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::PrimaryWindow,
};
use bevy_egui::{egui, EguiContexts};
use egui::{Align2, Color32, FontId, LayerId, RichText, Ui, UiBuilder, WidgetText};
use egui_dock::{DockArea, Style, TabViewer};
use purna_core::{ClassName, DataModel, InstanceId, PropKind, Value};

use crate::icons::icon;
use crate::{
    actions::PANELS,
    state::{Dock, LogLevel, RibbonTab, Scene, Tab, Tool, UiState},
    theme,
};

/// Draws the whole editor and keeps the 3D camera inside the viewport tab.
pub fn editor_ui(
    mut contexts: EguiContexts,
    mut dock: ResMut<Dock>,
    mut state: ResMut<UiState>,
    mut scene: ResMut<Scene>,
    diagnostics: Res<DiagnosticsStore>,
    view: Single<(&mut Camera, &mut Transform, &mut FreeCameraState)>,
    window: Single<&Window, With<PrimaryWindow>>,
) -> Result {
    let (mut camera, mut pose, mut controller) = view.into_inner();
    let ctx = contexts.ctx_mut()?.clone();
    if !state.theme_applied {
        theme::apply(&ctx, state.light);
        state.theme_applied = true;
    }

    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed());
    let frame_ms = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.smoothed());

    let timing = |suffix: &str| {
        diagnostics
            .iter()
            .find(|d| d.path().as_str().ends_with(suffix))
            .and_then(|d| d.smoothed())
    };
    let mut root = Ui::new(
        ctx.clone(),
        "purna_root".into(),
        UiBuilder::new()
            .layer_id(LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    if state.standalone {
        controller.enabled = false;
        controller.velocity = Vec3::ZERO;
        hud(&root, ctx.viewport_rect(), &scene.0, state.session.player);
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.actions.exit = true;
        }
        return Ok(());
    }
    if ctx.input(|i| i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::P)) {
        if !dock.visible(Tab::Properties) {
            dock.toggle(Tab::Properties);
        }
        if let Some(path) = dock.0.find_tab(&Tab::Properties) {
            let _ = dock.0.set_active_tab(path);
        }
        state.focus_properties = true;
    }
    egui::Panel::top("top").show(&mut root, |ui| {
        state.shortcuts(&ctx, &mut dock, &mut scene.0);
        menu_bar(ui, &mut state, &mut dock, &mut scene.0);
        ribbon_tabs(ui, &mut state, &mut dock, &mut scene.0);
        egui::ScrollArea::horizontal()
            .id_salt("tools")
            .show(ui, |ui| ribbon(ui, &mut state, &mut dock, &mut scene.0));
    });
    crate::dialogs::show(&ctx, &mut state, &mut dock, &mut scene.0);
    state.session.typing =
        ctx.text_edit_focused() || !state.viewport_rect.is_positive() || !window.focused;
    // Movement is keyboard-driven, not conditional on the mouse button or hover.
    controller.enabled = !state.session.typing
        && state.session.player.is_none()
        && state.actions.dialog.is_none()
        && !ctx.input(|i| i.modifiers.command || i.modifiers.alt);
    if !controller.enabled {
        controller.velocity = Vec3::ZERO;
    }
    if let Some(position) = state.actions.focus.take() {
        let target = Vec3::from_array(position);
        *pose =
            Transform::from_translation(target + Vec3::new(7., 6., 9.)).looking_at(target, Vec3::Y);
        let (yaw, pitch, _) = pose.rotation.to_euler(EulerRot::YXZ);
        controller.pitch = pitch;
        controller.yaw = yaw;
        controller.rotation_curve = None;
    }
    egui::Panel::bottom("status").show(&mut root, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} tool", state.tool.label())).color(theme::ACCENT));
            ui.separator();
            ui.label(format!(
                "{} selected",
                state.others.len() + usize::from(state.selection.is_some())
            ));
            ui.separator();
            ui.label(format!("{} parts", state.parts));
            ui.separator();
            let p = pose.translation;
            ui.label(format!("Camera  {:.1}, {:.1}, {:.1}", p.x, p.y, p.z));
            ui.separator();
            let mut steps = Vec::new();
            if state.snap_move {
                steps.push(format!("{:.1} studs", state.move_snap));
            }
            if state.snap_rotate {
                steps.push(format!("{:.1}°", state.rotate_snap));
            }
            ui.label(if steps.is_empty() {
                "Snap Off".to_owned()
            } else {
                format!("Snap {}", steps.join(" / "))
            });
            ui.separator();
            ui.label(if state.local_space { "Local" } else { "World" });
        });
    });

    state.viewport_rect = egui::Rect::NOTHING;

    let mut style = Style::from_egui(ctx.global_style().as_ref());
    style.tab.tab_body.inner_margin = egui::Margin::ZERO;
    style.tab.tab_body.stroke = egui::Stroke::NONE;
    style.tab_bar.fill_tab_bar = false;
    style.tab_bar.height = 23.;
    style.tab.minimum_width = Some(0.);
    style.tab.spacing = 2.;
    style.tab.hline_below_active_tab_name = true;
    style.separator.width = 2.;
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(&mut root, |ui| {
            let mut viewer = Viewer {
                cam: &camera,
                pose: GlobalTransform::from(*pose),
                state: &mut state,
                model: &mut scene.0,
                fps,
                frame_ms,
                cpu: timing("/main_opaque_pass_3d/elapsed_cpu"),
                clipped: timing("/main_opaque_pass_3d/clipper_primitives_out"),
                gpu: timing("/main_opaque_pass_3d/elapsed_gpu"),
            };
            DockArea::new(&mut dock.0)
                .style(style)
                .show_close_buttons(true)
                .show_add_buttons(true)
                .show_add_popup(true)
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(ui, &mut viewer);
        });

    // Keep the 3D camera inside the Viewport tab (egui points -> physical pixels).
    let scale = window.scale_factor();
    if state.drag.is_none() {
        state.commit(&scene.0);
    }
    let reset = std::mem::take(&mut state.reset_documents);
    let stale: Vec<_> = dock
        .0
        .iter_all_tabs()
        .filter_map(|(_, tab)| match tab {
            Tab::Document(id) if reset || scene.0.property(*id, "Source").is_none() => Some(*tab),
            _ => None,
        })
        .collect();
    for tab in stale {
        if let Some(path) = dock.0.find_tab(&tab) {
            dock.0.remove_tab(path);
        }
    }
    if std::mem::take(&mut state.focus_view) {
        if let Some(path) = dock.0.find_tab(&Tab::Viewport) {
            let _ = dock.0.set_active_tab(path);
        }
    }
    if let Some(id) = state.code.take() {
        let tab = Tab::Document(id);
        if !dock.visible(tab) {
            if let Some(path) = dock.0.find_tab(&Tab::Viewport) {
                if let Ok(node) = dock.0.node_mut(path.node_path()) {
                    node.insert_tab((path.tab.0 + 1).into(), tab);
                }
            }
        }
        if let Some(path) = dock.0.find_tab(&tab) {
            let _ = dock.0.set_active_tab(path);
        }
    }
    camera.is_active = state.viewport_rect.is_positive();
    let r = state.viewport_rect;
    if r.is_positive() {
        let pos = UVec2::new((r.min.x * scale) as u32, (r.min.y * scale) as u32);
        let size = UVec2::new((r.width() * scale) as u32, (r.height() * scale) as u32)
            .min(UVec2::new(window.physical_width(), window.physical_height()).saturating_sub(pos));
        if size.x > 0 && size.y > 0 {
            camera.viewport = Some(Viewport {
                physical_position: pos,
                physical_size: size,
                ..default()
            });
        }
    }
    Ok(())
}

fn menu_bar(ui: &mut Ui, state: &mut UiState, dock: &mut Dock, model: &mut DataModel) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 7.;
        ui.add(icon(ui, "Purna", 21.));

        ui.separator();
        for (name, items) in [
            (
                "File",
                &["New", "Open...", "Save", "Save As...", "Exit"][..],
            ),
            (
                "Edit",
                &[
                    "Undo",
                    "Redo",
                    "Cut",
                    "Copy",
                    "Paste",
                    "Duplicate",
                    "Rename",
                    "Delete",
                ][..],
            ),
            (
                "View",
                &[
                    "Explorer",
                    "Properties",
                    "Output",
                    "Assets",
                    "Save Layout",
                    "Load Layout",
                    "Reset Layout",
                    "Performance HUD",
                    "Light Theme",
                ][..],
            ),
            ("Model", &["Group", "Ungroup", "Anchor", "Lock"][..]),
            ("Test", &["Play", "Run", "Pause", "Stop"][..]),
            (
                "Window",
                &[
                    "Explorer",
                    "Properties",
                    "Output",
                    "Assets",
                    "Save Layout",
                    "Settings",
                    "Shortcuts",
                    "About Purna",
                ][..],
            ),
        ] {
            ui.menu_button(name, |ui| {
                ui.set_min_width(174.);
                for &item in items {
                    if matches!(
                        item,
                        "Save Layout" | "Exit" | "Cut" | "Performance HUD" | "Delete"
                    ) {
                        ui.separator();
                    }
                    if item == "Performance HUD" {
                        ui.checkbox(&mut state.show_stats, item);
                        continue;
                    }
                    let checked = PANELS
                        .iter()
                        .find(|(name, _)| *name == item)
                        .map(|(_, tab)| dock.visible(*tab))
                        .unwrap_or(item == "Light Theme" && state.light);
                    if ui.selectable_label(checked, item).clicked() {
                        state.dispatch(item, dock, model);
                        ui.close();
                    }
                }
            });
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.weak(
                state
                    .actions
                    .path
                    .as_ref()
                    .and_then(|p| p.file_name()?.to_str())
                    .unwrap_or("game.purna"),
            );
        });
    });
}

fn ribbon_tabs(ui: &mut Ui, state: &mut UiState, dock: &mut Dock, model: &mut DataModel) {
    ui.horizontal_wrapped(|ui| {
        ui.menu_button(" Test   ⏷ ", |ui| {
            if ui.button("Play      F5").clicked() {
                state.dispatch("Play", dock, model);
                ui.close();
            }
            if ui
                .button("Play Here")
                .on_hover_text("Spawn on the selected platform")
                .clicked()
            {
                state.dispatch("Play Here", dock, model);
                ui.close();
            }
            if ui.button("Run").clicked() {
                state.dispatch("Run", dock, model);
                ui.close();
            }
        });
        let running = state.actions.testing();
        for (name, enabled) in [
            ("Play", !running || state.actions.paused),
            ("Pause", running),
            ("Stop", running),
        ] {
            let button = egui::Button::image(icon(ui, name, 15.))
                .selected(name == "Pause" && state.actions.paused);

            if ui
                .add_enabled(enabled, button)
                .on_hover_text(name)
                .clicked()
            {
                state.dispatch(name, dock, model);
            }
        }
        ui.separator();
        ui.add_space((ui.available_width() * 0.5 - 230.).max(0.));
        for tab in RibbonTab::ALL {
            if ui
                .selectable_label(state.ribbon == tab, format!("   {}   ", tab.label()))
                .clicked()
            {
                state.ribbon = tab;
            }
        }
        ui.menu_button("+", |ui| {
            for (label, tab) in PANELS {
                if ui.selectable_label(dock.visible(tab), label).clicked() {
                    dock.toggle(tab);
                    ui.close();
                }
            }
        });
    });
}
fn ribbon_button(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let caption = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(11.),
        ui.visuals().text_color(),
    );
    let width = (caption.size().x + 10.).max(38.);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, 44.), egui::Sense::click());
    if selected || r.hovered() {
        ui.painter().rect_filled(
            egui::Rect::from_center_size(rect.center() - egui::vec2(0., 8.), egui::vec2(31., 28.)),
            4.,
            if selected {
                ui.visuals().selection.bg_fill
            } else {
                ui.visuals().widgets.hovered.weak_bg_fill
            },
        );
    }
    icon(ui, label, 19.).paint_at(
        ui,
        egui::Rect::from_center_size(rect.center() - egui::vec2(0., 8.), egui::Vec2::splat(19.)),
    );
    let origin = rect.center() + egui::vec2(0., 12.) - caption.size() * 0.5;
    ui.painter()
        .galley(origin, caption, ui.visuals().text_color());
    if label == "Transform" {
        r.clone()
            .on_hover_text("Drag: move · Shift: scale · Alt: rotate");
    }
    r.clicked()
}
fn ribbon(ui: &mut Ui, state: &mut UiState, dock: &mut Dock, model: &mut DataModel) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        if state.ribbon == RibbonTab::Home {
            for tool in [
                Tool::Select,
                Tool::Move,
                Tool::Scale,
                Tool::Rotate,
                Tool::Transform,
            ] {
                if ribbon_button(ui, tool.label(), state.tool == tool) {
                    state.tool = tool;
                }
            }
            ui.separator();
            ui.menu_button(if state.local_space { "Local" } else { "World" }, |ui| {
                ui.selectable_value(&mut state.local_space, true, "Local");
                ui.selectable_value(&mut state.local_space, false, "World");
            });
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut state.snap_move, "")
                        .on_hover_text("Move snap");
                    ui.add(
                        egui::DragValue::new(&mut state.move_snap)
                            .speed(0.1)
                            .range(0.1..=64.)
                            .fixed_decimals(1)
                            .suffix(" studs"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut state.snap_rotate, "")
                        .on_hover_text("Rotate snap");
                    ui.add(
                        egui::DragValue::new(&mut state.rotate_snap)
                            .range(0.1..=180.)
                            .fixed_decimals(1)
                            .suffix("°"),
                    );
                });
            });
            ui.separator();
        }
        let items: &[&str] = match state.ribbon {
            RibbonTab::Home => &["Part", "GUI", "Script", "Lock", "Anchor"],
            RibbonTab::Model => &[
                "Part",
                "Model",
                "Folder",
                "Group",
                "Ungroup",
                "Duplicate",
                "Lock",
                "Anchor",
            ],
            RibbonTab::Avatar => &[
                "Rig",
                "Movement",
                "Animate",
                "CameraService",
                "SpawnLocation",
                "Properties",
            ],
            RibbonTab::Ui => &["GUI", "Frame", "TextLabel", "TextButton", "ImageLabel"],
            RibbonTab::Script => &[
                "Script",
                "LocalScript",
                "ModuleScript",
                "Command Bar",
                "Disabled",
                "Rename",
                "Output",
            ],
        };
        for &label in items {
            let key = match label {
                "Lock" => "Locked",
                "Anchor" => "Anchored",
                _ => label,
            };
            let active =
                state.selection.and_then(|id| model.property(id, key)) == Some(&Value::Bool(true));
            if label == "Lock" {
                ui.separator();
            }
            let enabled = !matches!(label, "Lock" | "Anchor")
                || state
                    .selection
                    .and_then(|id| model.property(id, key))
                    .is_some();
            if ui
                .add_enabled_ui(enabled, |ui| ribbon_button(ui, label, active))
                .inner
            {
                state.dispatch(label, dock, model);
            }
            if label == "Part" {
                ui.menu_button("⏷", |ui| {
                    for (shape, name) in ["Block", "Sphere", "Cylinder", "Wedge", "Corner"]
                        .iter()
                        .enumerate()
                    {
                        if ui.button(*name).clicked() {
                            let previous = state.selection;
                            state.dispatch("Part", dock, model);
                            if let Some(id) = state.selection.filter(|id| Some(*id) != previous) {
                                let _ = model.set_property(id, "Shape", Value::Enum(shape));
                            }
                            ui.close();
                        }
                    }
                });
            }
        }
        if state.ribbon == RibbonTab::Home {
            ui.separator();
            for (label, tab) in PANELS.into_iter().take(3) {
                if ribbon_button(ui, label, dock.visible(tab)) {
                    dock.toggle(tab);
                }
            }
        }
    });
}

struct Viewer<'a> {
    cam: &'a Camera,
    pose: GlobalTransform,
    state: &'a mut UiState,
    model: &'a mut DataModel,
    fps: Option<f64>,
    frame_ms: Option<f64>,
    cpu: Option<f64>,
    clipped: Option<f64>,
    gpu: Option<f64>,
}

impl TabViewer for Viewer<'_> {
    type Tab = Tab;

    fn add_popup(&mut self, ui: &mut Ui, _path: egui_dock::NodePath) {
        ui.strong("Open script");
        let mut stack = vec![self.model.root()];
        egui::ScrollArea::vertical()
            .max_height(300.)
            .show(ui, |ui| {
                while let Some(id) = stack.pop() {
                    stack.extend(self.model.children(id).iter().rev().copied());
                    if self.model.property(id, "Source").is_some()
                        && ui.button(self.model.name(id).unwrap_or("Script")).clicked()
                    {
                        self.state.code = Some(id);
                        self.state.selection = Some(id);
                        ui.close();
                    }
                }
            });
    }
    fn title(&mut self, tab: &mut Tab) -> WidgetText {
        match tab {
            Tab::Viewport => {
                return format!(
                    "◈ {}",
                    self.state
                        .actions
                        .path
                        .as_ref()
                        .and_then(|p| p.file_name()?.to_str())
                        .unwrap_or("game.purna")
                )
                .into()
            }
            Tab::Document(id) => {
                return format!("<> {}", self.model.name(*id).unwrap_or("Script")).into()
            }
            Tab::Explorer => "Explorer",
            Tab::Properties => {
                if let Some(id) = self.state.selection {
                    if let Some(c) = self.model.class(id) {
                        return format!(
                            "Properties - {} \"{}\"",
                            c.name(),
                            self.model.name(id).unwrap_or_default()
                        )
                        .into();
                    }
                }
                "Properties"
            }
            Tab::Assets => "Assets",
            Tab::Output => "Output",
        }
        .into()
    }

    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::new(("purna_tab", format!("{tab:?}")))
    }

    fn scroll_bars(&self, tab: &Tab) -> [bool; 2] {
        [!matches!(tab, Tab::Viewport | Tab::Document(_) | Tab::Output); 2]
    }
    fn clear_background(&self, tab: &Tab) -> bool {
        *tab != Tab::Viewport
    }

    fn is_closeable(&self, tab: &Tab) -> bool {
        *tab != Tab::Viewport
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Tab) {
        match tab {
            Tab::Viewport => self.viewport(ui),
            Tab::Document(id) => crate::code::editor(ui, self.state, self.model, *id),
            Tab::Explorer => self.explorer(ui),
            Tab::Properties => self.properties(ui),
            Tab::Assets => self.assets(ui),
            Tab::Output => self.output(ui),
        }
    }
}

impl Viewer<'_> {
    fn assets(&mut self, ui: &mut Ui) {
        ui.heading("Toolbox");
        ui.label("Static MeshPart • OBJ / GLB");
        ui.add(
            egui::TextEdit::singleline(&mut self.state.import_path).hint_text("Local file path"),
        );
        if ui.button("Import mesh").clicked() {
            let path = std::path::PathBuf::from(self.state.import_path.trim().trim_matches('"'));
            match purna_render::import::load(&path) {
                Ok(g) => {
                    self.state.checkpoint(self.model);
                    let ws = self.model.service(ClassName::Workspace);
                    if let Ok(id) = self.model.create(ClassName::MeshPart, ws) {
                        let _ = self.model.set_geometry(id, g.vertices.into());
                        let _ = self.model.set_name(
                            id,
                            path.file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("MeshPart"),
                        );
                        let _ = self.model.set_property(id, "Size", Value::Vector3(g.size));
                        self.model.place_new(id);
                        self.state.selection = Some(id);
                        self.state.actions.focus = match self.model.property(id, "Position") {
                            Some(Value::Vector3(p)) => Some(*p),
                            _ => None,
                        };
                    }
                }
                Err(e) => self.state.output.push((LogLevel::Error, e)),
            }
        }
        ui.separator();
        ui.label("Built-in shapes");
        for (shape, label) in ["Block", "Sphere", "Cylinder", "Wedge", "CornerWedge"]
            .into_iter()
            .enumerate()
        {
            if ui.button(label).clicked() {
                self.state.checkpoint(self.model);
                let ws = self.model.service(ClassName::Workspace);
                if let Ok(id) = self.model.create(ClassName::Part, ws) {
                    let _ = self.model.set_name(id, label);
                    let _ = self.model.set_property(id, "Shape", Value::Enum(shape));
                    let _ = self.model.set_property(id, "Size", Value::Vector3([3.; 3]));
                    self.model.place_new(id);
                    self.state.selection = Some(id);
                }
            }
        }
    }
    fn viewport(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        self.state.viewport_rect = rect;
        crate::viewport::draw(ui, self.state, self.model, self.cam, &self.pose);
        if self.state.actions.testing() {
            hud(ui, rect, self.model, self.state.session.player);
            if self.state.actions.paused {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "PAUSED",
                    FontId::proportional(24.),
                    Color32::WHITE,
                );
            }
        }
        if !self.state.show_stats || rect.width() < 480. || rect.height() < 140. {
            return;
        }
        let ms = |time: Option<f64>| {
            time.map(|n| format!("{n:.2} ms"))
                .unwrap_or_else(|| "—".into())
        };
        let text =
            format!(
            "FPS {:>3.0}    Frame {:>5.1} ms\nCPU {}    GPU {}  · Opaque\nParts {}    Instances {}\nTriangles {}    Opaque out {}\n{}",
            self.fps.unwrap_or(0.0),
            self.frame_ms.unwrap_or(0.0),
            ms(self.cpu),ms(self.gpu),self.state.parts,self.model.len(),self.state.triangles,self.clipped.map(|p|format!("{p:.0}")).unwrap_or_else(||"n/a".into()),
            self.state.gpu
        );
        let pos = rect.right_top() + egui::vec2(-12.0, 12.0);
        let font = FontId::monospace(10.5);
        let galley = ui.painter().layout(text, font, Color32::WHITE, 350.);
        let box_rect = Align2::RIGHT_TOP.anchor_size(pos, galley.size() + egui::vec2(16.0, 10.0));
        ui.painter().rect_filled(
            box_rect,
            6.0,
            Color32::from_rgba_unmultiplied(20, 23, 29, 218),
        );
        ui.painter()
            .galley(box_rect.min + egui::vec2(8.0, 5.0), galley, Color32::WHITE);
    }

    fn explorer(&mut self, ui: &mut Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.state.explorer_filter)
                .hint_text("Search")
                .desired_width(f32::INFINITY),
        );
        ui.spacing_mut().item_spacing.y = 0.;
        ui.spacing_mut().interact_size.y = 16.;
        let mut actions = Vec::new();
        let filter = self.state.explorer_filter.to_lowercase();
        let root = self.model.root();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for child in self.model.children(root).to_vec() {
                tree_node(
                    ui,
                    self.model,
                    self.state.selection,
                    &filter,
                    child,
                    &mut actions,
                );
            }
        });
        for action in actions {
            match action {
                ExplorerAction::Edit(id) => {
                    self.state.others.clear();
                    self.state.selection = Some(id);
                    self.state.code = Some(id);
                }
                ExplorerAction::Select(id) => {
                    self.state.others.clear();
                    self.state.selection = Some(id);
                }
                ExplorerAction::Insert(parent, class) => {
                    if self.model.locked(parent) {
                        continue;
                    }
                    self.state.checkpoint(self.model);
                    if let Ok(id) = self.model.create(class, parent) {
                        self.model.place_new(id);
                        self.state.actions.entry = class.name().to_owned();
                        self.state.actions.dialog = Some("Rename");
                        self.state.selection = Some(id);
                    }
                }
                ExplorerAction::Toggle(id, key) => {
                    if self.model.locked(id) && key != "Locked" {
                        continue;
                    }
                    if let Some(Value::Bool(old)) = self.model.property(id, key).cloned() {
                        self.state.checkpoint(self.model);
                        if let Err(err) = self.model.set_property(id, key, Value::Bool(!old)) {
                            self.state.output.push((LogLevel::Error, err.to_string()));
                        }
                    }
                }
                ExplorerAction::Reparent(id, parent) => {
                    if self.model.protected_tree(id)
                        || self.model.locked(parent)
                        || self.model.parent(id) == Some(parent)
                    {
                        continue;
                    }
                    let mut next = self.model.clone();
                    match next.reparent(id, parent) {
                        Ok(()) => {
                            self.state.checkpoint(self.model);
                            *self.model = next;
                            self.state.selection = Some(id);
                        }
                        Err(err) => self.state.output.push((LogLevel::Warn, err.to_string())),
                    }
                }
                ExplorerAction::Delete(id) => {
                    if self.model.protected_tree(id) {
                        continue;
                    }
                    self.state.checkpoint(self.model);
                    if self.model.destroy(id).is_ok()
                        && self
                            .state
                            .selection
                            .is_some_and(|s| self.model.class(s).is_none())
                    {
                        self.state.selection = None;
                    }
                }
            }
        }
    }

    fn properties(&mut self, ui: &mut Ui) {
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.state.property_filter)
                .hint_text("Filter Properties (Ctrl+Shift+P)")
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.state.focus_properties) {
            search.request_focus();
        }
        let Some(id) = self.state.selection else {
            ui.label(RichText::new("Nothing selected").color(theme::TEXT_DIM));
            return;
        };
        let Some(class) = self.model.class(id) else {
            self.state.selection = None;
            return;
        };

        if self.model.locked(id) {
            ui.label("Locked • unlock to edit");
            if self.model.property(id, "Locked") == Some(&Value::Bool(true))
                && ui.button("Unlock").clicked()
            {
                self.state.checkpoint(self.model);
                let _ = self.model.set_property(id, "Locked", Value::Bool(false));
            }
            return;
        }
        if matches!(
            class,
            ClassName::Script | ClassName::LocalScript | ClassName::ModuleScript
        ) && ui.button("Open Script Editor").clicked()
        {
            self.state.code = Some(id)
        }
        let filter = self.state.property_filter.to_lowercase();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut categories: Vec<&str> = Vec::new();
            for def in class.properties() {
                if !categories.contains(&def.category) {
                    categories.push(def.category);
                }
            }
            for category in categories {
                egui::CollapsingHeader::new(category)
                    .default_open(true)
                    .show(ui, |ui| {
                        if category == "Data" {
                            if "name".contains(&filter) {
                                ui.horizontal(|ui| {
                                    ui.label("Name");
                                    let mut name =
                                        self.model.name(id).unwrap_or_default().to_owned();
                                    if ui.text_edit_singleline(&mut name).changed() {
                                        self.state.checkpoint(self.model);
                                        let _ = self.model.set_name(id, &name);
                                    }
                                });
                            }
                            if "classname".contains(&filter) {
                                ui.weak(format!("ClassName    {}", class.name()));
                            }
                        }
                        for def in class.properties().filter(|d| d.category == category) {
                            if (class == ClassName::MeshPart && def.name == "Shape")
                                || def.name == "Source"
                            {
                                continue;
                            }
                            if !filter.is_empty() && !def.name.to_lowercase().contains(&filter) {
                                continue;
                            }
                            let Some(mut value) = self.model.property(id, def.name).cloned() else {
                                continue;
                            };
                            let changed = ui
                                .horizontal(|ui| {
                                    ui.label(def.name);
                                    edit_value(ui, &def.kind, &mut value)
                                })
                                .inner;
                            if changed {
                                self.state.checkpoint(self.model);
                                let _ = self.model.set_property(id, def.name, value);
                            }
                        }
                    });
            }
            self.metadata(ui, id);
        });
    }

    fn metadata(&mut self, ui: &mut Ui, id: InstanceId) {
        egui::CollapsingHeader::new("Attributes").show(ui, |ui| {
            let attributes = self.model.attributes(id).cloned().unwrap_or_default();
            for (key, mut value) in attributes {
                let kind = match &value {
                    Value::Text(_) => PropKind::Text(""),
                    Value::Number(n) => PropKind::Number(*n),
                    Value::Bool(b) => PropKind::Bool(*b),
                    Value::Vector3(v) => PropKind::Vector3(*v),
                    Value::Color3(v) => PropKind::Color3(*v),
                    Value::Enum(_) => continue,
                };
                ui.horizontal(|ui| {
                    let delete = ui.small_button("−").clicked();
                    ui.label(&key);
                    if delete || edit_value(ui, &kind, &mut value) {
                        self.state.checkpoint(self.model);
                        let _ = self
                            .model
                            .set_attribute(id, &key, (!delete).then_some(value));
                    }
                });
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.state.attribute_key)
                    .hint_text("Attribute name"),
            );
            ui.horizontal(|ui| {
                choose(
                    ui,
                    "attribute_kind",
                    &mut self.state.attribute_type,
                    &["Text", "Number", "Bool", "Vector3", "Color3"],
                );
                if ui.button("Add").clicked() {
                    let key = self.state.attribute_key.trim().to_owned();
                    if self
                        .model
                        .attributes(id)
                        .is_ok_and(|attrs| attrs.contains_key(&key))
                    {
                        self.state
                            .output
                            .push((LogLevel::Warn, "Attribute already exists".into()));
                        return;
                    }
                    let value = match self.state.attribute_type {
                        1 => Value::Number(0.),
                        2 => Value::Bool(false),
                        3 => Value::Vector3([0.; 3]),
                        4 => Value::Color3([1.; 3]),
                        _ => Value::Text(String::new()),
                    };
                    self.state.checkpoint(self.model);
                    match self.model.set_attribute(id, &key, Some(value)) {
                        Ok(()) => self.state.attribute_key.clear(),
                        Err(e) => self.state.output.push((LogLevel::Warn, e.to_string())),
                    }
                }
            });
        });
        egui::CollapsingHeader::new("Tags").show(ui, |ui| {
            for tag in self.model.tags(id).cloned().unwrap_or_default() {
                if ui.small_button(format!("−  {tag}")).clicked() {
                    self.state.checkpoint(self.model);
                    let _ = self.model.set_tag(id, &tag, false);
                }
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.state.tag_key)
                        .desired_width(110.)
                        .hint_text("Tag name"),
                );
                if ui.button("Add").clicked() {
                    self.state.checkpoint(self.model);
                    match self.model.set_tag(id, &self.state.tag_key, true) {
                        Ok(()) => self.state.tag_key.clear(),
                        Err(e) => self.state.output.push((LogLevel::Warn, e.to_string())),
                    }
                }
            });
        });
    }

    fn output(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("command_line")
            .show(ui, |ui| crate::code::bar(ui, self.state, self.model));
        ui.horizontal(|ui| {
            choose(
                ui,
                "messages",
                &mut self.state.output_level,
                &["All Messages", "Info", "Warnings", "Errors"],
            );
            choose(
                ui,
                "contexts",
                &mut self.state.output_context,
                &["All Contexts", "Studio", "Server", "Client"],
            );
            ui.checkbox(&mut self.state.wrap_output, "Wrap");
            ui.add_space((ui.available_width() - 225.).max(0.));
            ui.add(
                egui::TextEdit::singleline(&mut self.state.output_filter)
                    .hint_text("Filter...")
                    .desired_width(168.),
            );
            let (rect, clear) = ui.allocate_exact_size(egui::vec2(18., 18.), egui::Sense::click());
            let center = rect.center();
            let pen = egui::Stroke::new(
                1.2,
                if clear.hovered() {
                    Color32::LIGHT_RED
                } else {
                    theme::TEXT_DIM
                },
            );
            for (x, y, u, v) in [
                (-6., -4., 6., -4.),
                (-2., -6., 2., -6.),
                (-4., -3., -3., 6.),
                (4., -3., 3., 6.),
                (-3., 6., 3., 6.),
                (0., -2., 0., 4.),
            ] {
                ui.painter()
                    .line_segment([center + egui::vec2(x, y), center + egui::vec2(u, v)], pen);
            }
            if clear.on_hover_text("Clear Output").clicked() {
                self.state.output.clear();
            }
        });
        let filter = self.state.output_filter.to_lowercase();
        let wrap = self.state.wrap_output;
        egui::ScrollArea::new([!wrap, true])
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                for (level, line) in &self.state.output {
                    let severity = match level {
                        LogLevel::Info => 1,
                        LogLevel::Warn => 2,
                        LogLevel::Error => 3,
                    };
                    let mut fields = line.splitn(3, '\t');
                    let (source, time, text) = match (fields.next(), fields.next(), fields.next()) {
                        (Some(source), Some(time), Some(text)) => (source, time, text),
                        _ => ("Studio", "0.000", line.as_str()),
                    };
                    let context = match source {
                        "Client" => 3,
                        "Server" => 2,
                        _ => 1,
                    };
                    if (self.state.output_level != 0 && self.state.output_level != severity)
                        || (self.state.output_context != 0 && self.state.output_context != context)
                    {
                        continue;
                    }
                    if !filter.is_empty() && !line.to_lowercase().contains(&filter) {
                        continue;
                    }
                    let color = match level {
                        LogLevel::Info if context != 1 => ui.visuals().text_color(),
                        LogLevel::Info => Color32::from_rgb(0x6c, 0xb4, 0xff),
                        LogLevel::Warn => Color32::from_rgb(0xff, 0xc1, 0x4d),
                        LogLevel::Error => Color32::from_rgb(0xff, 0x6b, 0x6b),
                    };
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(time).monospace().color(theme::TEXT_DIM));
                        ui.label(
                            RichText::new(source)
                                .monospace()
                                .color(Color32::from_rgb(108, 180, 255)),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(text).color(color).monospace().size(13.),
                            )
                            .wrap_mode(if wrap {
                                egui::TextWrapMode::Wrap
                            } else {
                                egui::TextWrapMode::Extend
                            })
                            .selectable(true),
                        );
                    });
                }
            });
    }
}

fn choose(ui: &mut Ui, id: &str, index: &mut usize, items: &[&str]) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(items[*index])
        .show_ui(ui, |ui| {
            for (i, &label) in items.iter().enumerate() {
                ui.selectable_value(index, i, label);
            }
        });
}

enum ExplorerAction {
    Edit(InstanceId),
    Select(InstanceId),
    Insert(InstanceId, ClassName),
    Delete(InstanceId),
    Toggle(InstanceId, &'static str),
    Reparent(InstanceId, InstanceId),
}

fn matches_filter(model: &DataModel, id: InstanceId, filter: &str) -> bool {
    filter.is_empty()
        || model
            .name(id)
            .is_some_and(|n| n.to_lowercase().contains(filter))
        || model
            .children(id)
            .iter()
            .any(|c| matches_filter(model, *c, filter))
}

fn tree_node(
    ui: &mut Ui,
    model: &DataModel,
    selection: Option<InstanceId>,
    filter: &str,
    id: InstanceId,
    actions: &mut Vec<ExplorerAction>,
) {
    if !matches_filter(model, id, filter) {
        return;
    }
    let name = model.name(id).unwrap_or("?");
    let class = model.class(id);
    let children = model.children(id);
    let mut insert = None;
    let mut row = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        let key = if matches!(name, "StarterCharacterScripts" | "StarterPlayerScripts")
            && class == Some(ClassName::Folder)
        {
            name
        } else if model.locked(id) {
            "Lock"
        } else {
            class.map(|c| c.name()).unwrap_or("Part")
        };
        ui.add(icon(ui, key, 14.));
        let label = RichText::new(name).size(13.);
        let label_response = ui.selectable_label(
            selection == Some(id),
            if model.property(id, "Visible") == Some(&Value::Bool(false)) {
                label.weak()
            } else {
                label
            },
        );
        if let Some(parent) =
            class.filter(|c| ClassName::INSERTABLE.iter().any(|&x| c.accepts_child(x)))
        {
            let key = ui.id().with(("insert", id));
            let rect = label_response.rect.expand2(egui::vec2(32., 0.));
            let hover = ui.rect_contains_pointer(rect)
                || ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
            if hover {
                let popup = ui.menu_button("+", |ui| {
                    ui.set_width(215.);
                    let mut query = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
                    ui.add(egui::TextEdit::singleline(&mut query).hint_text("Search"))
                        .request_focus();
                    ui.data_mut(|d| d.insert_temp(key, query.clone()));
                    let mut classes = ClassName::INSERTABLE.to_vec();
                    classes.sort_by_key(|c| c.name());
                    egui::ScrollArea::vertical()
                        .max_height(255.)
                        .show(ui, |ui| {
                            for group in ["Scripts", "Other"] {
                                ui.weak(group);
                                for &c in &classes {
                                    if c.name().ends_with("Script") != (group == "Scripts")
                                        || !parent.accepts_child(c)
                                        || !c.name().to_lowercase().contains(&query.to_lowercase())
                                    {
                                        continue;
                                    }
                                    ui.horizontal(|ui| {
                                        ui.add(icon(ui, c.name(), 14.));
                                        if ui.button(c.name()).clicked() {
                                            insert = Some(c);
                                            ui.close();
                                        }
                                    });
                                }
                            }
                        });
                });
                ui.data_mut(|d| d.insert_temp(key, popup.inner.is_some()));
            }
        }
        label_response
    };
    let response = if children.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(16.);
            row(ui)
        })
        .inner
    } else {
        egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.make_persistent_id(id),
            matches!(class, Some(ClassName::Workspace | ClassName::StarterPlayer))
                || !filter.is_empty(),
        )
        .show_header(ui, row)
        .body(|ui| {
            for &child in children {
                tree_node(ui, model, selection, filter, child, actions);
            }
        })
        .1
        .inner
    };
    if let Some(c) = insert {
        actions.push(ExplorerAction::Insert(id, c));
    }
    let response = response.interact(egui::Sense::click_and_drag());
    if class.is_some_and(|c| !c.is_service()) {
        response.dnd_set_drag_payload(id);
    }
    if let Some(source) = response.dnd_release_payload::<InstanceId>() {
        actions.push(ExplorerAction::Reparent(*source, id));
    }
    if response.double_clicked()
        && matches!(
            class,
            Some(ClassName::Script | ClassName::LocalScript | ClassName::ModuleScript)
        )
    {
        actions.push(ExplorerAction::Edit(id));
    } else if response.clicked() {
        actions.push(ExplorerAction::Select(id));
    }
    response.context_menu(|ui| {
        if let Some(parent) = class.filter(|p| {
            ClassName::INSERTABLE
                .iter()
                .any(|&child| p.accepts_child(child))
        }) {
            ui.menu_button("Insert Object", |ui| {
                for class in ClassName::INSERTABLE {
                    if parent.accepts_child(*class) && ui.button(class.name()).clicked() {
                        actions.push(ExplorerAction::Insert(id, *class));
                        ui.close();
                    }
                }
            });
        }
        for key in ["Visible", "Locked"] {
            if let Some(Value::Bool(active)) = model.property(id, key) {
                if ui.selectable_label(*active, key).clicked() {
                    actions.push(ExplorerAction::Toggle(id, key));
                    ui.close();
                }
            }
        }
        if class.is_some_and(|c| !c.is_service()) && ui.button("Delete").clicked() {
            actions.push(ExplorerAction::Delete(id));
            ui.close();
        }
    });
}

/// Draws an editor for one property value; returns true when it changed.
fn edit_value(ui: &mut Ui, kind: &PropKind, value: &mut Value) -> bool {
    match (kind, value) {
        (PropKind::Bool(_), Value::Bool(b)) => ui.checkbox(b, "").changed(),
        (PropKind::Number(_), Value::Number(n)) => {
            ui.add(egui::DragValue::new(n).speed(0.1)).changed()
        }
        (PropKind::Text(_), Value::Text(s)) => ui.text_edit_singleline(s).changed(),
        (PropKind::Vector3(_), Value::Vector3(v)) => {
            let mut changed = false;
            for axis in v.iter_mut() {
                changed |= ui.add(egui::DragValue::new(axis).speed(0.1)).changed();
            }
            changed
        }
        (PropKind::Color3(_), Value::Color3(c)) => ui.color_edit_button_rgb(c).changed(),
        (PropKind::Enum(options, _), Value::Enum(i)) => {
            let mut changed = false;
            egui::ComboBox::from_id_salt(options.as_ptr())
                .selected_text(options.get(*i).copied().unwrap_or("?"))
                .show_ui(ui, |ui| {
                    for (idx, opt) in options.iter().enumerate() {
                        changed |= ui.selectable_value(i, idx, *opt).changed();
                    }
                });
            changed
        }
        _ => false,
    }
}

fn hud(ui: &Ui, rect: egui::Rect, model: &DataModel, player: Option<InstanceId>) {
    let mut y = rect.top() + 26.;
    let painter = ui.painter().with_clip_rect(rect);
    if let Some(&id) = player.and_then(|id| model.parent(id)).and_then(|id| {
        model
            .children(id)
            .iter()
            .find(|&&i| model.class(i) == Some(ClassName::Humanoid))
    }) {
        if let Some(Value::Number(hp)) = model.property(id, "Health") {
            let max = 100_f64;
            let area = egui::Rect::from_min_size(
                rect.left_bottom() + egui::vec2(16., -78.),
                egui::vec2(216., 60.),
            );
            painter.rect_filled(area, 10., Color32::from_rgba_unmultiplied(14, 19, 29, 228));
            painter.text(
                area.min + egui::vec2(14., 11.),
                Align2::LEFT_TOP,
                "HEALTH",
                FontId::proportional(13.),
                Color32::WHITE,
            );
            painter.text(
                area.right_top() + egui::vec2(-14., 11.),
                Align2::RIGHT_TOP,
                format!("{hp:.0} / {max:.0}"),
                FontId::monospace(13.),
                Color32::WHITE,
            );
            let mut bar =
                egui::Rect::from_min_size(area.min + egui::vec2(14., 37.), egui::vec2(188., 8.));
            painter.rect_filled(bar, 4., Color32::from_gray(63));
            let ratio = (hp / max.max(1.)).clamp(0., 1.) as f32;
            bar.set_width(bar.width() * ratio);
            painter.rect_filled(
                bar,
                4.,
                if ratio < 0.25 {
                    Color32::from_rgb(255, 91, 99)
                } else {
                    Color32::from_rgb(62, 220, 163)
                },
            );
        }
    }
    let mut widgets: Vec<_> = model
        .children(model.service(ClassName::StarterGui))
        .iter()
        .rev()
        .copied()
        .collect();
    while let Some(id) = widgets.pop() {
        if model.property(id, "Enabled") == Some(&Value::Bool(false)) {
            continue;
        }
        widgets.extend(model.children(id).iter().rev().copied());
        if let Some(Value::Text(text)) = model.property(id, "Text") {
            if text.is_empty() {
                continue;
            }
            let p = egui::pos2(rect.left() + 30., y);
            let g = ui.painter().layout(
                text.clone(),
                FontId::proportional(16.),
                Color32::WHITE,
                (rect.width() * 0.45).max(60.),
            );
            let panel = egui::Rect::from_min_size(p, g.size()).expand2(egui::vec2(15., 9.));
            ui.painter()
                .rect_filled(panel, 6., Color32::from_rgba_unmultiplied(18, 21, 28, 221));
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    panel.min + egui::vec2(5., 7.),
                    egui::vec2(3., panel.height() - 14.),
                ),
                2.,
                theme::ACCENT,
            );
            y += panel.height() + 7.;
            ui.painter().galley(p, g, Color32::WHITE);
        }
    }
}
