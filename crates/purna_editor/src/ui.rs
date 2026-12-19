//! Editor layout: menu bar, ribbon, dock area, status bar.

use bevy::{
    camera::Viewport,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::PrimaryWindow,
};
use bevy_egui::{egui, EguiContext, EguiContexts};
use egui::{Align2, Color32, FontId, LayerId, RichText, Ui, UiBuilder, WidgetText};
use egui_dock::{DockArea, Style, TabViewer};

use crate::{
    state::{Dock, LogLevel, RibbonTab, Tab, Tool, UiState},
    theme,
};

/// Draws the whole editor and keeps the 3D camera inside the viewport tab.
pub fn editor_ui(
    mut contexts: EguiContexts,
    mut dock: ResMut<Dock>,
    mut state: ResMut<UiState>,
    diagnostics: Res<DiagnosticsStore>,
    mut camera: Single<&mut Camera, Without<EguiContext>>,
    window: Single<&Window, With<PrimaryWindow>>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    if !state.theme_applied {
        theme::apply(&ctx);
        state.theme_applied = true;
    }

    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed());
    let frame_ms = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.smoothed());

    let mut root = Ui::new(
        ctx.clone(),
        "purna_root".into(),
        UiBuilder::new()
            .layer_id(LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    egui::Panel::top("top").show(&mut root, |ui| {
        menu_bar(ui);
        ribbon_tabs(ui, &mut state);
        ribbon(ui, &mut state);
    });
    egui::Panel::bottom("status").show(&mut root, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} tool", state.tool.label())).color(theme::ACCENT));
            ui.separator();
            ui.label("0 selected");
            ui.separator();
            ui.label(if state.local_space { "Local" } else { "Global" });
        });
    });

    let style = Style::from_egui(ctx.global_style().as_ref());
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(&mut root, |ui| {
            let mut viewer = Viewer {
                state: &mut state,
                fps,
                frame_ms,
            };
            DockArea::new(&mut dock.0)
                .style(style)
                .show_close_buttons(false)
                .show_inside(ui, &mut viewer);
        });

    // Keep the 3D camera inside the Viewport tab (egui points -> physical pixels).
    let scale = window.scale_factor();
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

fn menu_bar(ui: &mut Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        for (name, items) in [
            (
                "File",
                &["New", "Open...", "Save", "Save As...", "Exit"][..],
            ),
            (
                "Edit",
                &["Undo", "Redo", "Cut", "Copy", "Paste", "Duplicate"][..],
            ),
            (
                "View",
                &["Explorer", "Properties", "Output", "Reset Layout"][..],
            ),
            ("Model", &["Group", "Ungroup", "Anchor", "Lock"][..]),
            ("Test", &["Play", "Run", "Stop"][..]),
            ("Window", &["Settings", "Shortcuts", "About Purna"][..]),
        ] {
            ui.menu_button(name, |ui| {
                for item in items {
                    // Actions are wired up in later stages.
                    if ui.button(*item).clicked() {
                        ui.close();
                    }
                }
            });
        }
    });
}

fn ribbon_tabs(ui: &mut Ui, state: &mut UiState) {
    ui.horizontal(|ui| {
        for tab in RibbonTab::ALL {
            let selected = state.ribbon == tab;
            if ui.selectable_label(selected, tab.label()).clicked() {
                state.ribbon = tab;
            }
        }
    });
}

fn ribbon_button(ui: &mut Ui, label: &str, selected: bool) -> bool {
    ui.add(
        egui::Button::new(label)
            .selected(selected)
            .min_size(egui::vec2(54.0, 34.0)),
    )
    .clicked()
}

fn ribbon(ui: &mut Ui, state: &mut UiState) {
    ui.horizontal(|ui| match state.ribbon {
        RibbonTab::Home => {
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
            let space = if state.local_space { "Local" } else { "Global" };
            if ribbon_button(ui, space, false) {
                state.local_space = !state.local_space;
            }
            ui.vertical(|ui| {
                ui.add(
                    egui::DragValue::new(&mut state.move_snap)
                        .speed(0.1)
                        .range(0.0..=64.0)
                        .suffix(" studs"),
                );
                ui.add(
                    egui::DragValue::new(&mut state.rotate_snap)
                        .speed(1.0)
                        .range(0.0..=180.0)
                        .suffix("\u{b0}"),
                );
            });
            ui.separator();
            for label in ["Part", "GUI", "Script", "Lock", "Anchor"] {
                ribbon_button(ui, label, false);
            }
        }
        other => {
            ui.label(
                RichText::new(format!("{} tools: coming in a later stage", other.label()))
                    .color(theme::TEXT_DIM),
            );
        }
    });
}

struct Viewer<'a> {
    state: &'a mut UiState,
    fps: Option<f64>,
    frame_ms: Option<f64>,
}

impl TabViewer for Viewer<'_> {
    type Tab = Tab;

    fn title(&mut self, tab: &mut Tab) -> WidgetText {
        match tab {
            Tab::Viewport => "game.purna",
            Tab::Explorer => "Explorer",
            Tab::Properties => "Properties",
            Tab::Output => "Output",
        }
        .into()
    }

    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::new(("purna_tab", format!("{tab:?}")))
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
            Tab::Explorer => self.explorer(ui),
            Tab::Properties => self.properties(ui),
            Tab::Output => self.output(ui),
        }
    }
}

impl Viewer<'_> {
    fn viewport(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        self.state.viewport_rect = rect;
        let text = format!(
            "FPS {:.0}   frame {:.1} ms",
            self.fps.unwrap_or(0.0),
            self.frame_ms.unwrap_or(0.0)
        );
        let pos = rect.right_top() + egui::vec2(-12.0, 12.0);
        let font = FontId::monospace(12.0);
        let galley = ui.painter().layout_no_wrap(text, font, Color32::WHITE);
        let box_rect = Align2::RIGHT_TOP.anchor_size(pos, galley.size() + egui::vec2(16.0, 10.0));
        ui.painter()
            .rect_filled(box_rect, 6.0, Color32::from_black_alpha(150));
        ui.painter()
            .galley(box_rect.min + egui::vec2(8.0, 5.0), galley, Color32::WHITE);
    }

    fn explorer(&mut self, ui: &mut Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.state.explorer_filter)
                .hint_text("Search")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Static preview; Stage 3 binds this to the real Instance tree.
            for service in purna_core::SERVICES {
                let filter = self.state.explorer_filter.to_lowercase();
                if !filter.is_empty() && !service.to_lowercase().contains(&filter) {
                    continue;
                }
                if *service == "Workspace" {
                    egui::CollapsingHeader::new(*service)
                        .default_open(true)
                        .show(ui, |ui| {
                            for child in ["Camera", "Terrain", "Baseplate"] {
                                ui.label(child);
                            }
                        });
                } else {
                    ui.label(*service);
                }
            }
        });
    }

    fn properties(&mut self, ui: &mut Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.state.property_filter)
                .hint_text("Filter Properties (Ctrl+Shift+P)")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(8.0);
        ui.label(RichText::new("Nothing selected").color(theme::TEXT_DIM));
    }

    fn output(&mut self, ui: &mut Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.state.output_filter)
                .hint_text("Filter...")
                .desired_width(f32::INFINITY),
        );
        let filter = self.state.output_filter.to_lowercase();
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for (level, line) in &self.state.output {
                    if !filter.is_empty() && !line.to_lowercase().contains(&filter) {
                        continue;
                    }
                    let color = match level {
                        LogLevel::Info => Color32::from_rgb(0x6c, 0xb4, 0xff),
                        LogLevel::Warn => Color32::from_rgb(0xff, 0xc1, 0x4d),
                        LogLevel::Error => Color32::from_rgb(0xff, 0x6b, 0x6b),
                    };
                    ui.label(RichText::new(line).color(color).monospace());
                }
            });
    }
}
