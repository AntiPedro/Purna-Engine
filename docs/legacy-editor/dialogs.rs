use crate::{
    actions::SHORTCUTS,
    state::{Dock, UiState},
    theme,
};
use bevy_egui::egui::{self, Key};
use purna_core::{ClassName, DataModel, Value};
use std::time::{Duration, Instant};

const TEMPLATES: [&str; 12] = [
    "Baseplate",
    "Flat Terrain",
    "Obby",
    "Coin Rush",
    "Gate Puzzle",
    "Relay Run",
    "Laser Dash",
    "Color Code",
    "Tycoon",
    "Third Person Adventure",
    "FPS",
    "Racing",
];

fn template(name: &str) -> Result<DataModel, purna_core::CoreError> {
    if let Some(i) = purna_core::games::NAMES.iter().position(|&n| name == n) {
        return purna_core::games::example(i);
    }
    let mut scene = DataModel::new();
    let ws = scene.service(ClassName::Workspace);
    let mut add =
        |label: &str, position: [f32; 3], size: [f32; 3]| -> Result<(), purna_core::CoreError> {
            let id = scene.create(ClassName::Part, ws)?;
            scene.set_name(id, label)?;
            scene.set_property(id, "Position", Value::Vector3(position))?;
            scene.set_property(id, "Size", Value::Vector3(size))?;
            scene.set_property(id, "Anchored", Value::Bool(true))
        };
    match name {
        "Flat Terrain" => {
            if let Some(base) = scene
                .children(ws)
                .iter()
                .copied()
                .find(|&id| scene.name(id) == Some("Baseplate"))
            {
                scene.set_property(base, "Material", Value::Enum(4))?;
                scene.set_property(base, "Color", Value::Color3([0.33, 0.55, 0.29]))?;
            }
        }
        "Tycoon" => {
            for x in [-18., 18.] {
                add("Plot", [x, 0.25, 0.], [28., 0.5, 32.])?;
            }
        }
        "Third Person Adventure" => {
            for x in [-5., 5.] {
                add("Pillar", [x, 5., -18.], [2., 10., 2.])?;
            }
            add("Gateway", [0., 11., -18.], [12., 2., 2.])?;
        }
        "FPS" => {
            for x in [-12., 12.] {
                for z in [-12., 12.] {
                    add("Cover", [x, 2., z], [6., 4., 2.])?;
                }
            }
        }
        "Racing" => {
            for x in [-24., 24.] {
                add("Straight", [x, 0.1, 0.], [12., 0.2, 80.])?;
            }
            for z in [-46., 46.] {
                add("Turn", [0., 0.1, z], [60., 0.2, 12.])?;
            }
        }
        _ => {}
    }
    Ok(scene)
}

pub fn show(ctx: &egui::Context, state: &mut UiState, dock: &mut Dock, model: &mut DataModel) {
    if state.actions.started.is_none() {
        state.actions.started = Some(Instant::now());
        state.actions.load_preferences();
        state.actions.dialog = Some("Purna Engine");
    }
    let Some(title) = state.actions.dialog else {
        return;
    };
    let response = egui::Modal::new("purna_dialog".into()).show(ctx, |ui| {
        let launcher = matches!(title, "Purna Engine" | "Start" | "New");
        ui.set_min_width(if launcher { 520. } else { 330. });
        if launcher {
            ui.spacing_mut().item_spacing = egui::vec2(10., 10.);
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.add(crate::icons::icon(ui, "Purna", 32.));
                ui.heading(
                    egui::RichText::new(if title == "New" {
                        "New project"
                    } else {
                        "Purna Studio"
                    })
                    .strong()
                    .size(23.),
                );
                ui.weak(concat!("v", env!("CARGO_PKG_VERSION")));
            });
        } else {
            ui.heading(egui::RichText::new(title).color(theme::ACCENT));
        }
        ui.separator();
        if state.actions.dirty && matches!(title, "Open..." | "New" | "Exit") {
            ui.label("Continuing will discard unsaved changes.");
        }
        match title {
            "Purna Engine" => {
                ui.label("Studio  /  Rust + Bevy");
                if state
                    .actions
                    .started
                    .is_some_and(|t| t.elapsed() >= Duration::from_millis(650))
                {
                    state.actions.dialog = Some("Start");
                }
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            "Start" => {
                ui.horizontal(|ui| {
                    for (label, text, icon) in [
                        ("New", "New project", "Part"),
                        ("Open...", "Open project…", "Folder"),
                    ] {
                        let mut btn = egui::Button::image_and_text(
                            crate::icons::icon(ui, icon, 21.),
                            egui::RichText::new(text).strong(),
                        );
                        if label == "New" {
                            btn = btn.fill(theme::ACCENT.gamma_multiply(0.3));
                        }
                        if ui.add_sized([255., 52.], btn).clicked() {
                            state.dispatch(label, dock, model);
                        }
                    }
                });
                ui.add_space(5.);
                ui.strong("Recent projects");
                if state.actions.recent.is_empty() {
                    ui.weak("Open a .purna file or choose a template to get started.");
                }
                for path in state.actions.recent.clone() {
                    if ui.button(path.display().to_string()).clicked() {
                        state.actions.entry = path.display().to_string();
                        match state.file(model, true) {
                            Ok(()) => state.actions.dialog = None,
                            Err(err) => state.actions.error = err,
                        }
                    }
                }
            }
            "New" => {
                ui.weak("Choose a starting scene. Press F5 to play or F8 to stop.");
                for (playable, section) in [(true, "Playable games"), (false, "Starter scenes")] {
                    ui.strong(section);
                    let names: Vec<_> = TEMPLATES
                        .into_iter()
                        .filter(|n| purna_core::games::NAMES.contains(n) == playable)
                        .collect();
                    for row in names.chunks(2) {
                        ui.horizontal(|ui| {
                            for &name in row {
                                let icon = crate::icons::icon(
                                    ui,
                                    if playable { "Play" } else { "Part" },
                                    18.,
                                );
                                if ui
                                    .add_sized(
                                        [255., 42.],
                                        egui::Button::image_and_text(icon, name),
                                    )
                                    .clicked()
                                {
                                    match template(name) {
                                        Ok(new) => {
                                            state.new_scene(model, new);
                                            state.actions.dialog = None;
                                        }
                                        Err(e) => state.actions.error = e.to_string(),
                                    }
                                }
                            }
                        });
                    }
                }
            }
            "Open..." | "Save As..." | "Rename" => {
                ui.label(if title == "Rename" {
                    "Object name"
                } else {
                    "Project path (.purna)"
                });
                if ui.text_edit_singleline(&mut state.actions.entry).changed() {
                    state.actions.overwrite = None;
                    state.actions.error.clear();
                }
                if ui.button("Confirm").clicked() {
                    let result = if title == "Rename" {
                        if let Some(id) = state.selection.filter(|id| {
                            !model.locked(*id) && !state.actions.entry.trim().is_empty()
                        }) {
                            state.checkpoint(model);
                            model
                                .set_name(id, state.actions.entry.trim())
                                .map_err(|e| e.to_string())
                        } else {
                            Err("A selection and name are required".into())
                        }
                    } else {
                        state.file(model, title == "Open...")
                    };
                    match result {
                        Ok(()) => state.actions.dialog = None,
                        Err(e) => state.actions.error = e,
                    }
                }
            }
            "Settings" => {
                if ui.checkbox(&mut state.light, "Light theme").changed() {
                    state.theme_applied = false;
                }
                for label in ["Save Layout", "Load Layout", "Reset Layout", "Shortcuts"] {
                    if ui.button(label).clicked() {
                        state.dispatch(label, dock, model);
                    }
                }
            }
            "Shortcuts" => {
                egui::ScrollArea::vertical()
                    .max_height(400.)
                    .show(ui, |ui| {
                        for &(name, key, ctrl) in SHORTCUTS {
                            let binding = state
                                .actions
                                .bindings
                                .entry(name.into())
                                .or_insert((key, ctrl));
                            ui.horizontal(|ui| {
                                ui.label(name);
                                ui.checkbox(&mut binding.1, "Ctrl");
                                egui::ComboBox::from_id_salt(name)
                                    .selected_text(binding.0.name())
                                    .show_ui(ui, |ui| {
                                        for &key in Key::ALL {
                                            ui.selectable_value(&mut binding.0, key, key.name());
                                        }
                                    });
                            });
                        }
                    });
                if ui.button("Restore defaults").clicked() {
                    state.actions.bindings.clear();
                }
                let mut used = Vec::new();
                let conflict = state.actions.bindings.values().any(|v| {
                    let duplicate = used.contains(v);
                    used.push(*v);
                    duplicate
                });
                if conflict {
                    ui.colored_label(
                        egui::Color32::RED,
                        "Duplicate shortcut: choose a unique binding",
                    );
                }
                if ui
                    .add_enabled(!conflict, egui::Button::new("Save shortcuts"))
                    .clicked()
                {
                    match state.actions.save_preferences() {
                        Ok(()) => state.actions.dialog = None,
                        Err(e) => state.actions.error = e,
                    }
                }
            }
            "About Purna" => {
                ui.label(concat!("Purna Engine Studio  ", env!("CARGO_PKG_VERSION")));
                ui.label("Bevy 0.20.1  ·  egui 0.36");
            }
            "Exit" if ui.button("Exit Studio").clicked() => state.actions.exit = true,
            _ => {}
        }
        if !state.actions.error.is_empty() {
            ui.colored_label(egui::Color32::RED, &state.actions.error);
        }
        if title != "Purna Engine"
            && ui
                .button(if title == "Start" {
                    "Continue to editor"
                } else {
                    "Close"
                })
                .clicked()
        {
            state.actions.dialog = None;
        }
    });
    if response.should_close() {
        state.actions.dialog = None;
    }
    if state.actions.dialog != Some(title) {
        state.actions.overwrite = None;
        state.actions.error.clear();
    }
}
