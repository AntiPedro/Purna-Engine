// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
impl Editor {
    pub(crate) fn properties(&mut self, ui: &mut Ui) {
        let filter = ui.add(
            TextEdit::singleline(&mut self.panes.prop)
                .hint_text(tr("Filter Properties (Ctrl+Shift+P)"))
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.bar.focus) {
            filter.request_focus()
        }
        let Some(id) = self.selection else { return };
        let Some(class) = self.model.class(id) else {
            return;
        };
        let q = self.panes.prop.to_lowercase();
        let matches = |name: &str| name.to_lowercase().contains(&q);
        let layout = &*purna_core::schema::LAYOUT;
        let mut groups = vec!["Data", "Behavior", "Permissions"];
        for p in class.properties() {
            let category = layout
                .category_override
                .get(p.name)
                .map_or(p.category, String::as_str);
            if !groups.contains(&category) {
                groups.push(category)
            }
        }
        if self.model.property(id, "Anchored").is_some() {
            groups.push("Part")
        }
        groups.sort_by_key(|g| {
            layout
                .category_order
                .iter()
                .position(|s| s == g)
                .unwrap_or(usize::MAX)
        });
        groups.dedup();
        ScrollArea::vertical().id_salt(id).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            for group in groups {
                let mut props: Vec<_> = class
                    .properties()
                    .filter(|p| {
                        let category = if matches!(p.name, "Anchored" | "CanCollide" | "CanTouch") {
                            "Part"
                        } else {
                            layout
                                .category_override
                                .get(p.name)
                                .map_or(p.category, String::as_str)
                        };
                        category == group
                            && !layout.hidden.iter().any(|k| k == p.name)
                            && matches(p.name)
                    })
                    .collect();
                props.sort_by_key(|p| {
                    layout
                        .priority
                        .iter()
                        .position(|k| k == p.name)
                        .unwrap_or(usize::MAX)
                });
                if !q.is_empty()
                    && props.is_empty()
                    && !(group == "Data" && (matches("Name") || matches("ClassName")))
                {
                    continue;
                }
                egui::CollapsingHeader::new(tr(group))
                    .default_open(
                        group != "Permissions" && !layout.collapsed.iter().any(|k| k == group),
                    )
                    .id_salt((id, group, q.is_empty()))
                    .show(ui, |ui| {
                        if group == "Permissions" {
                            ui.weak(if self.model.locked(id) {
                                "Locked"
                            } else {
                                "Unlocked"
                            });
                        }
                        ui.spacing_mut().text_edit_width = 105.;
                        ui.spacing_mut().interact_size.x = 32.;
                        egui::Grid::new((id, group))
                            .min_col_width(84.)
                            .striped(true)
                            .show(ui, |ui| {
                                if group == "Data" {
                                    if matches("Name") {
                                        ui.label("Name");
                                        let mut name =
                                            self.model.name(id).unwrap_or_default().to_owned();
                                        if ui.text_edit_singleline(&mut name).changed() {
                                            let r = rename(&mut self.model, id, &name);
                                            self.changed(r)
                                        }
                                        ui.end_row();
                                    }
                                    if matches("ClassName") {
                                        ui.weak("ClassName");
                                        ui.weak(class.name());
                                        ui.end_row();
                                    }
                                }
                                for p in props {
                                    if let Some(mut v) = self.model.property(id, p.name).cloned() {
                                        let label = ui.label(p.name).on_hover_ui(|ui| {
                                            let api = &*purna_core::schema::API;
                                            if let Some(m) = api.member(class.name(), p.name) {
                                                ui.label(format!(
                                                    "{}.{} : {}",
                                                    class.name(),
                                                    p.name,
                                                    m["type"]["name"].as_str().unwrap_or("?")
                                                ));
                                                if let Some(value) =
                                                    api.default_value(class.name(), p.name)
                                                {
                                                    ui.weak(format!("API: {value}"));
                                                }
                                            }
                                        });
                                        let mut changed = false;
                                        label.context_menu(|ui| {
                                            if ui.button(tr("Reset to Default")).clicked() {
                                                v = p.default_value();
                                                changed = true;
                                                ui.close_menu();
                                            }
                                            if ui.button(tr("Copy Value")).clicked() {
                                                self.panes.copied = Some(v.clone());
                                                ui.close_menu();
                                            }
                                            if let Some(x) = &self.panes.copied {
                                                if ui.button(tr("Paste Value")).clicked() {
                                                    v = x.clone();
                                                    changed = true;
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                        if ui
                                            .horizontal(|ui| {
                                                edit_value(ui, p.name, &p.kind, &mut v)
                                            })
                                            .inner
                                            || changed
                                        {
                                            let r = self.model.set_property(id, p.name, v);
                                            self.changed(r)
                                        }
                                        ui.end_row();
                                    }
                                }
                            });
                    });
            }
            for (i, label) in ["Attributes", "Tags"].into_iter().enumerate() {
                if !matches(label) {
                    continue;
                }
                ui.collapsing(label, |ui| {
                    let entries: Vec<_> = if i == 0 {
                        self.model
                            .attributes(id)
                            .into_iter()
                            .flat_map(|a| a.iter().map(|(k, v)| (k.clone(), format!("{v:?}"))))
                            .collect()
                    } else {
                        self.model
                            .tags(id)
                            .into_iter()
                            .flat_map(|a| a.iter().map(|k| (k.clone(), String::new())))
                            .collect()
                    };
                    for (k, v) in entries {
                        ui.horizontal(|ui| {
                            if ui.small_button("×").clicked() {
                                let r = if i == 0 {
                                    self.model.set_attribute(id, &k, None)
                                } else {
                                    self.model.set_tag(id, &k, false)
                                };
                                self.changed(r)
                            }
                            ui.label(format!("{k} {v}"));
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.panes.meta[i])
                                .desired_width(130.)
                                .hint_text(if i == 0 { "name=value" } else { "Tag" }),
                        );
                        if ui.button("Add").clicked() {
                            let text = std::mem::take(&mut self.panes.meta[i]);
                            let r = if i == 0 {
                                let (k, v) = text.split_once('=').unwrap_or((&text, ""));
                                self.model.set_attribute(id, k, Some(Value::Text(v.into())))
                            } else {
                                self.model.set_tag(id, &text, true)
                            };
                            self.changed(r)
                        }
                    });
                });
            }
        });
    }
}
