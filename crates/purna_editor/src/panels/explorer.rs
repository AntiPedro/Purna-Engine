// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
/// Height of one Explorer row.
const ROW: f32 = 24.;
impl Editor {
    pub(crate) fn explorer(&mut self, ui: &mut Ui) {
        kit::search_field(ui, &mut self.query, tr("Search"));
        ui.add_space(4.);
        ui.spacing_mut().item_spacing.y = 0.;
        let key = (
            self.model.tree_revision(),
            self.query.clone(),
            self.panes.closed_ws,
            self.panes.open.clone(),
        );
        if self.panes.row_key != key {
            self.panes.row_key = key;
            self.panes.rows.clear();
            let q = self.query.to_lowercase();
            let mut stack: Vec<_> = self
                .model
                .children(self.model.root())
                .iter()
                .rev()
                .map(|&id| (id, 0usize))
                .collect();
            while let Some((id, depth)) = stack.pop() {
                if q.is_empty()
                    || self
                        .model
                        .name(id)
                        .is_some_and(|n| n.to_lowercase().contains(&q))
                {
                    self.panes.rows.push((id, depth));
                }
                if !q.is_empty()
                    || if self.model.class(id) == Some(C::Workspace) {
                        !self.panes.closed_ws
                    } else {
                        self.panes.open.contains(&id)
                    }
                {
                    stack.extend(
                        self.model
                            .children(id)
                            .iter()
                            .rev()
                            .map(|&c| (c, depth + 1)),
                    );
                }
            }
        }
        if !ui.ctx().wants_keyboard_input() && ui.rect_contains_pointer(ui.max_rect()) {
            let delta = ui.input(|i| {
                i32::from(i.key_pressed(egui::Key::ArrowDown))
                    - i32::from(i.key_pressed(egui::Key::ArrowUp))
            });
            if delta != 0 && !self.panes.rows.is_empty() {
                let idx = self
                    .panes
                    .rows
                    .iter()
                    .position(|v| Some(v.0) == self.selection)
                    .map_or(0, |i| {
                        (i as i32 + delta).clamp(0, self.panes.rows.len() as i32 - 1) as usize
                    });
                let id = self.panes.rows[idx].0;
                self.select(Some(id), false);
                self.panes.reveal = Some(id);
            }
        }
        let mut scroll = ScrollArea::vertical();
        if let Some(id) = self.panes.reveal.take() {
            if let Some(i) = self.panes.rows.iter().position(|row| row.0 == id) {
                scroll = scroll
                    .vertical_scroll_offset((i as f32 * ROW - ui.available_height() * 0.5).max(0.));
            }
        }
        scroll.show_rows(ui, ROW, self.panes.rows.len(), |ui, range| {
            for idx in range {
                let (id, depth) = self.panes.rows[idx];
                let Some(class) = self.model.class(id) else {
                    continue;
                };
                let name = self.model.name(id).unwrap_or_default().to_owned();
                let search = !self.query.is_empty();
                let opened = if class == C::Workspace {
                    !self.panes.closed_ws
                } else {
                    self.panes.open.contains(&id)
                };
                if !search || name.to_lowercase().contains(&self.query.to_lowercase()) {
                    let (row, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), ROW),
                        egui::Sense::hover(),
                    );
                    if self.panes.reveal == Some(id) {
                        ui.scroll_to_rect(row, None);
                        self.panes.reveal = None;
                    }
                    let hovered = ui.rect_contains_pointer(row);
                    if self.selection == Some(id) || self.history.extra.contains(&id) || hovered {
                        ui.painter().rect_filled(
                            row,
                            kit::cr(8.),
                            if self.selection == Some(id) {
                                theme::Pal::alpha(theme::pal().fg, 48)
                            } else {
                                theme::pal().hover
                            },
                        );
                    }
                    let x = row.left() + if search { 0. } else { depth as f32 * 15. };
                    let y = row.center().y;
                    if !search && !self.model.children(id).is_empty() {
                        let arrow = egui::pos2(x + 8., y);
                        kit::paint_icon(
                            ui,
                            egui::Rect::from_center_size(arrow, egui::Vec2::splat(12.)),
                            if opened {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            },
                            theme::pal().muted,
                        );
                        if ui
                            .interact(
                                egui::Rect::from_center_size(arrow, egui::vec2(16., ROW - 2.)),
                                ui.id().with((id, "expand")),
                                egui::Sense::click(),
                            )
                            .clicked()
                        {
                            if class == C::Workspace {
                                self.panes.closed_ws = opened
                            } else if opened {
                                self.panes.open.remove(&id);
                            } else {
                                self.panes.open.insert(id);
                            }
                        }
                    }
                    let key = if matches!(
                        name.as_str(),
                        "StarterCharacterScripts" | "StarterPlayerScripts"
                    ) {
                        &name
                    } else {
                        class.name()
                    };
                    icon(ui, key, 15.).paint_at(
                        ui,
                        egui::Rect::from_center_size(
                            egui::pos2(x + 23., y),
                            egui::Vec2::splat(15.),
                        ),
                    );
                    let mut body = row;
                    body.min.x = x + 34.;
                    body.max.x -= 22.;
                    if let Some((_, buf, first)) = self.panes.rename.as_mut().filter(|r| r.0 == id)
                    {
                        let r = ui.put(body, TextEdit::singleline(buf).id_salt(id));
                        if *first {
                            r.request_focus();
                            r.scroll_to_me(None);
                            *first = false;
                        } else if r.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                match rename(&mut self.model, id, buf) {
                                    Ok(()) => self.session.dirty = true,
                                    Err(e) => self.panes.error(e.to_string()),
                                }
                            }
                            self.panes.rename = None
                        }
                    } else {
                        ui.painter().with_clip_rect(body).text(
                            body.left_center(),
                            egui::Align2::LEFT_CENTER,
                            &name,
                            egui::FontId::proportional(13.),
                            theme::pal().fg,
                        );
                        body.min.x = x + 15.;
                        let r = ui.interact(body, ui.id().with(id), egui::Sense::click_and_drag());
                        if self.play.is_none() {
                            if !class.is_service() {
                                r.dnd_set_drag_payload(id);
                            }
                            if let Some(source) = r.dnd_release_payload::<InstanceId>() {
                                if *source != id
                                    && !self.model.locked(id)
                                    && !self.model.protected_tree(*source)
                                {
                                    let result = self.model.reparent(*source, id);
                                    if result.is_ok() {
                                        self.select(Some(*source), false);
                                        self.show_new(*source, id);
                                    }
                                    self.changed(result);
                                }
                            }
                        }
                        if r.secondary_clicked() {
                            self.select(Some(id), false);
                        }
                        if self.play.is_none() {
                            r.context_menu(|ui| self.object_menu(ui));
                        }
                        if r.clicked() {
                            self.select(
                                Some(id),
                                ui.input(|i| i.modifiers.ctrl || i.modifiers.shift),
                            )
                        }
                        if r.double_clicked() {
                            self.viewport.camera.frame(&self.model, id);
                        }
                        if r.double_clicked() && script(class) {
                            self.panes.script(id)
                        }
                        if hovered && C::INSERTABLE.iter().any(|&c| class.accepts_child(c)) {
                            let plus = egui::Rect::from_center_size(
                                egui::pos2(row.right() - 13., y),
                                egui::Vec2::splat(22.),
                            );
                            if ui
                                .put(plus, |ui: &mut Ui| {
                                    kit::icon_btn(ui, "plus", 22., 13., true)
                                })
                                .clicked()
                            {
                                self.insert_at(id, egui::pos2(row.right() - 241., row.bottom()))
                            }
                        }
                    }
                }
            }
        });
    }
}
