//! Draws the game GUI over the Studio viewport with `purna_hud` and feeds Play input to it.
use super::*;
use egui::Rect;
use purna_core::gui;

fn text_of(m: &DataModel, id: InstanceId, key: &str) -> String {
    match m.property(id, key) {
        Some(Value::Text(s)) => s.clone(),
        _ => String::new(),
    }
}

fn offset_position(mut position: [f32; 4], delta: [f32; 2], scale: f32) -> [f32; 4] {
    position[1] += delta[0] / scale;
    position[3] += delta[1] / scale;
    position
}
impl Editor {
    fn drag_gui(
        &mut self,
        layers: &[purna_hud::Layer],
        response: &egui::Response,
        ui: &Ui,
    ) -> bool {
        let primary = egui::PointerButton::Primary;
        let (origin, pointer, add, alt) = ui.input(|i| {
            (
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                i.modifiers.ctrl || i.modifiers.shift,
                i.modifiers.alt,
            )
        });
        if response.drag_started_by(primary) && !alt {
            self.history.gui_drag.clear();
            self.history.gui_captured = false;
            self.history.gui_shift = [0.; 2];
            if let Some((item, _)) = purna_hud::picks(&self.model, layers, origin).top {
                self.history.gui_captured = true;
                if !self.selected(item.id) {
                    self.select(Some(item.id), add);
                }
                let mut managed = false;
                for id in self.selection_roots() {
                    if self.model.locked(id) {
                        continue;
                    }
                    if self.model.parent(id).is_some_and(|parent| {
                        self.model.children(parent).iter().any(|&child| {
                            matches!(
                                self.model.class(child),
                                Some(C::UIListLayout | C::UIGridLayout)
                            )
                        })
                    }) {
                        managed = true;
                        continue;
                    }
                    if let Some(Value::UDim2(v)) = self.model.property(id, "Position") {
                        self.history.gui_drag.push((id, *v));
                    }
                }
                self.history.gui_start = self
                    .history
                    .gui_drag
                    .first()
                    .and_then(|d| purna_hud::canvas_rect(layers, d.0));
                if managed {
                    self.panes.info("UIListLayout / UIGridLayout controls Position. Change LayoutOrder instead.");
                }
            }
        }
        let active = self.history.gui_captured;
        if active {
            if let (Some(start), Some(end)) = (origin, pointer) {
                for (id, position) in self.history.gui_drag.clone() {
                    let Some(delta) = purna_hud::canvas_delta(layers, id, start, end) else {
                        continue;
                    };
                    let scale = self.gui_scale(id);
                    let mut delta = delta;
                    // Snap the object that was grabbed; the rest of the selection follows.
                    if Some(id) == self.history.gui_drag.first().map(|d| d.0) {
                        if let Some(mut rect) = self.history.gui_start {
                            rect[0] += delta[0];
                            rect[1] += delta[1];
                            self.designer.guides.clear();
                            self.history.gui_shift = self.gui_snap(layers, id, rect);
                        }
                    }
                    delta[0] += self.history.gui_shift[0];
                    delta[1] += self.history.gui_shift[1];
                    let result = self.model.set_property(
                        id,
                        "Position",
                        Value::UDim2(offset_position(position, delta, scale)),
                    );
                    match result {
                        Ok(()) => self.session.dirty = true,
                        Err(e) => self.panes.error(e.to_string()),
                    }
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.history.gui_captured = false;
                self.history.gui_drag.clear();
                self.designer.guides.clear();
            }
        }
        active
    }

    /// Paints every GUI layer and handles its input. Returns true when the GUI took the pointer,
    /// so the 3D scene must ignore it.
    pub(super) fn gui_overlay(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        response: &egui::Response,
    ) -> bool {
        let camera = self.viewport.camera;
        if let Some(state) = self.play.as_mut() {
            state.sim.set_screen(if self.designer.screen == 0 {
                [view.width(), view.height()]
            } else {
                ui_designer::SCREENS[self.designer.screen].1
            });
        }
        let viewport = &mut self.viewport;
        let screen = Some(ui_designer::SCREENS[self.designer.screen].1).filter(|s| s[0] > 0.);
        let canvas = self
            .play
            .as_ref()
            .map_or(self.bar.canvas, |s| s.sim.canvas().is_some());
        let layers = if canvas {
            vec![purna_hud::screen_layer(&self.model, view, screen)]
        } else {
            purna_hud::preview_layers(&self.model, camera, view, screen, |m, eye, dir| {
                viewport.pick(m, eye, dir)
            })
        };
        let picks = purna_hud::picks(&self.model, &layers, response.hover_pos());
        let editing = self.play.as_ref().and_then(|s| s.sim.focus());
        let base = ui.painter_at(view);
        let playing = self.play.is_some();
        let source = if let Some(state) = &self.play {
            Some(purna_hud::EffectSource::Play(&state.sim))
        } else {
            self.selection
                .filter(|&id| {
                    !self.panes.hide_effect_preview
                        && matches!(
                            self.model.class(id),
                            Some(C::ParticleEmitter | C::Smoke | C::Fire | C::Sparkles)
                        )
                })
                .map(|id| {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(33));
                    purna_hud::EffectSource::Preview(id, ui.input(|i| i.time))
                })
        };
        let source = source.unwrap_or(purna_hud::EffectSource::Scene);
        if let Some((scene, _)) = self.viewport.scene.as_mut().filter(|_| !canvas) {
            scene.sprites = purna_hud::particle_sprites(&self.model, &source, camera);
            purna_hud::paint_world(
                &self.model,
                source,
                scene,
                camera,
                view,
                &base,
                &mut self.viewport.images,
            );
        }
        if let Some(state) = &mut self.play {
            if let Some(data) = state.sim.canvas() {
                state.canvas.assets = self.session.assets;
                state.canvas.paint(&base, view, &state.root, &data);
                for msg in state.canvas.warnings.drain(..) {
                    self.panes.push("Canvas2D", 2, msg);
                }
            }
        }
        purna_hud::paint(
            &self.model,
            &base,
            view,
            &layers,
            &mut self.viewport.images,
            picks.button.as_ref().filter(|_| playing).map(|b| b.0.id),
            editing,
            self.selection.filter(|_| !playing),
        );
        if !playing {
            for &id in &self.history.extra {
                if let Some(rect) = purna_hud::screen_rect(&layers, id) {
                    base.rect_stroke(
                        rect,
                        0.,
                        (1.5, Color32::LIGHT_BLUE),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            if self.designer_panel(ui, view, &layers) {
                return true;
            }
            if self.resize_gui(&layers, response, ui)
                || self.marquee_gui(&layers, response, ui)
                || self.drag_gui(&layers, response, ui)
            {
                return true;
            }
            if response.clicked() {
                if let Some((item, _)) = picks.top {
                    self.select(
                        Some(item.id),
                        ui.input(|i| i.modifiers.shift || i.modifiers.ctrl),
                    );
                    return true;
                }
            }
            return false;
        }
        // The focused TextBox is edited with a native egui field placed over it.
        let field = editing.and_then(|id| purna_hud::screen_rect(&layers, id));
        let (pressed, released, secondary, wheel, at, enter) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                i.pointer.secondary_clicked(),
                i.smooth_scroll_delta,
                i.pointer.interact_pos(),
                i.key_pressed(egui::Key::Enter),
            )
        });
        let Some(state) = self.play.as_mut() else {
            return false;
        };
        let inside = response.hovered() && state.pad.is_empty();
        state.gui.update(
            &mut state.sim,
            &mut self.model,
            &picks,
            purna_hud::Buttons {
                inside,
                pressed: pressed && state.pad.is_empty(),
                released,
                secondary,
                wheel,
            },
        );
        if let (Some(id), Some(area)) = (state.sim.focus(), field) {
            let mut text = text_of(&self.model, id, "Text");
            let font = purna_hud::field_font(&self.model, &layers, id, &text);
            let multiline = gui::flag(&self.model, id, "MultiLine", false);
            let edit = if multiline {
                egui::TextEdit::multiline(&mut text)
            } else {
                egui::TextEdit::singleline(&mut text)
            };
            let edit = if let Some(font) = font {
                edit.font(font)
            } else {
                edit
            };
            let out = ui.put(area, edit.id_salt(("gui-textbox", id)).char_limit(4096));
            if out.changed() {
                let _ = self.model.set_property(id, "Text", Value::Text(text));
            }
            if state.editing != Some(id) {
                out.request_focus();
                state.editing = Some(id);
            } else if out.lost_focus() {
                let submitted = enter && !multiline;
                state.sim.set_focus(&mut self.model, None, submitted);
                state.editing = None;
            }
        } else {
            state.editing = None;
        }
        // A press outside the view also releases the box.
        if pressed && !inside && state.sim.focus().is_some() {
            let over_field = field.zip(at).is_some_and(|(f, p)| f.contains(p));
            if !over_field {
                state.sim.set_focus(&mut self.model, None, false);
            }
        }
        picks.opaque
    }
}

#[test]
fn moving_gui_keeps_position_scales() {
    assert_eq!(
        offset_position([0.5, 2., 0.25, 3.], [20., -10.], 2.),
        [0.5, 12., 0.25, -2.]
    );
}
