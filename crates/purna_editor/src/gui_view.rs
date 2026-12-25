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

impl Editor {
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
            state.sim.set_screen([view.width(), view.height()]);
        }
        let viewport = &mut self.viewport;
        let layers = purna_hud::layers(&self.model, camera, view, |m, eye, dir| {
            viewport.pick(m, eye, dir)
        });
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
        if let Some((scene, _)) = &self.viewport.scene {
            purna_hud::paint_world(
                &self.model,
                source.unwrap_or(purna_hud::EffectSource::Scene),
                scene,
                camera,
                view,
                &base,
                &mut self.viewport.images,
            );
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
            return match (response.clicked(), picks.top) {
                (true, Some((item, _))) => {
                    self.selection = Some(item.id);
                    true
                }
                _ => false,
            };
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
        let inside = response.hovered();
        state.gui.update(
            &mut state.sim,
            &mut self.model,
            &picks,
            purna_hud::Buttons {
                inside,
                pressed,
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
