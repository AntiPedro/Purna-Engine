// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
use egui::{RichText, ScrollArea, TextEdit};
use purna_core::PropKind;
use purna_script::Message;
use std::collections::HashSet;
#[derive(Default)]
pub(super) struct Panes {
    open: HashSet<InstanceId>,
    rows: Vec<(InstanceId, usize)>,
    row_key: (u64, String, bool, HashSet<InstanceId>),
    reveal: Option<InstanceId>,
    closed_ws: bool,
    pub rename: Option<(InstanceId, String, bool)>,
    pub pending: Option<InstanceId>,
    pub reset: bool,
    pub keep: Option<InstanceId>,
    pub add: bool,
    insert: Option<(InstanceId, egui::Pos2, bool)>,
    search: String,
    mesh_path: String,
    prop: String,
    copied: Option<Value>,
    meta: [String; 2],
    log: Vec<(f64, &'static str, usize, String, usize)>,
    start: Option<std::time::Instant>,
    context: usize,
    level: usize,
    wrap: bool,
    cmd: String,
}
impl Panes {
    pub(super) fn push(&mut self, context: &'static str, level: usize, text: String) {
        if let Some(row) = self
            .log
            .last_mut()
            .filter(|l| l.1 == context && l.2 == level && l.3 == text)
        {
            row.4 += 1;
            return;
        }
        let t = self
            .start
            .get_or_insert_with(std::time::Instant::now)
            .elapsed()
            .as_secs_f64();
        if self.log.len() >= 1500 {
            self.log.remove(0);
        }
        self.log.push((t, context, level, text, 1));
    }
    pub fn error(&mut self, s: String) {
        self.push("Studio", 3, s)
    }
    pub fn info(&mut self, s: &str) {
        self.push("Studio", 1, s.into())
    }
    fn script(&mut self, id: InstanceId) {
        self.pending = Some(id)
    }
}
fn rename(
    m: &mut DataModel,
    id: InstanceId,
    requested: &str,
) -> std::result::Result<(), purna_core::CoreError> {
    let base = requested.trim();
    if base.is_empty() || m.locked(id) {
        return Ok(());
    }
    let mut name = base.to_string();
    if let Some(parent) = m.parent(id) {
        let mut n = 2;
        while m
            .children(parent)
            .iter()
            .any(|&other| other != id && m.name(other) == Some(&name))
        {
            name = format!("{base}{n}");
            n += 1;
        }
    }
    m.set_name(id, &name)
}
fn script(c: C) -> bool {
    matches!(c, C::Script | C::LocalScript | C::ModuleScript)
}
fn options(c: C, q: &str) -> Vec<C> {
    let mut list: Vec<_> = C::INSERTABLE
        .iter()
        .copied()
        .filter(|&k| {
            purna_core::schema::support(k.name()) != purna_core::schema::Support::Placeholder
                && c.accepts_child(k)
                && k.name().to_lowercase().contains(&q.to_lowercase())
        })
        .collect();
    list.sort_by_key(|&k| match k {
        C::Script => (0, ""),
        C::LocalScript => (1, ""),
        C::ModuleScript => (2, ""),
        _ => (3, k.name()),
    });
    list
}
impl Editor {
    pub(super) fn show_new(&mut self, id: InstanceId, parent: InstanceId) {
        self.panes.reveal = Some(id);
        self.panes.closed_ws = false;
        self.panes.open.insert(parent);
    }
    pub(super) fn open_starter(&mut self, name: &str) {
        let root = self.model.service(C::StarterPlayer);
        for &folder in self.model.children(root) {
            if let Some(id) = self.model.child(folder, name) {
                self.selection = Some(id);
                self.panes.open.extend([root, folder]);
                self.panes.reveal = Some(id);
                self.panes.script(id);
                return;
            }
        }
        self.panes.error(format!("Missing {name}"))
    }
    pub(super) fn insert_at(&mut self, parent: InstanceId, pos: egui::Pos2) {
        self.selection = Some(parent);
        self.panes.search.clear();
        self.panes.insert = Some((parent, pos, true));
    }
    pub(super) fn popup(&mut self, ctx: &egui::Context) {
        let Some((parent, pos, first)) = self.panes.insert else {
            return;
        };
        let Some(class) = self.model.class(parent) else {
            self.panes.insert = None;
            return;
        };
        let mut selected = None;
        let area = egui::Area::new("Insert Object".into())
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(226.);
                    let r = ui.add(
                        TextEdit::singleline(&mut self.panes.search)
                            .hint_text(tr("Insert Object"))
                            .desired_width(f32::INFINITY),
                    );
                    if first {
                        r.request_focus();
                        self.panes.insert = Some((parent, pos, false))
                    }
                    let choices = options(class, &self.panes.search);
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        selected = choices.first().copied()
                    }
                    ScrollArea::vertical().max_height(285.).show(ui, |ui| {
                        if choices.is_empty() {
                            ui.weak(tr("No matching objects"));
                        }
                        let category = |c: C| {
                            if script(c) {
                                "Scripts"
                            } else {
                                c.data_category().unwrap_or("Other")
                            }
                        };
                        for label in [
                            "Scripts",
                            "Other",
                            "Parts",
                            "Character",
                            "Lighting",
                            "Physics",
                            "Values",
                            "Events",
                            "GUI",
                            "Effects",
                            "Sound",
                        ] {
                            if choices.iter().any(|&c| category(c) == label) {
                                ui.weak(tr(label));
                                for c in choices.iter().filter(|&&c| category(c) == label) {
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 21.],
                                            egui::Button::image_and_text(
                                                icon(ui, c.name(), 15.),
                                                RichText::new(c.name()),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(tr(
                                            if purna_core::schema::support(c.name())
                                                == purna_core::schema::Support::Full
                                            {
                                                "Full"
                                            } else {
                                                "Partial"
                                            },
                                        ))
                                        .clicked()
                                    {
                                        selected = Some(*c)
                                    }
                                }
                            }
                        }
                        if !self.panes.search.is_empty() {
                            let q = self.panes.search.to_lowercase();
                            let api = &*purna_core::schema::API;
                            let mut stubs: Vec<_> = api
                                .classes
                                .keys()
                                .filter(|n| {
                                    purna_core::schema::support(n)
                                        == purna_core::schema::Support::Placeholder
                                        && n.to_lowercase().contains(&q)
                                })
                                .collect();
                            stubs.sort();
                            if !stubs.is_empty() {
                                ui.separator();
                                ui.weak(format!("{} ({})", tr("Placeholder"), stubs.len()));
                                for n in stubs.iter().take(24) {
                                    ui.add_enabled(
                                        false,
                                        egui::Button::new(n.as_str()).frame(false),
                                    )
                                    .on_disabled_hover_text(api.icon(n).unwrap_or(""));
                                }
                            }
                        }
                    });
                });
            });
        if let Some(c) = selected {
            match self.add(parent, c) {
                Ok(()) => {
                    self.query.clear();
                    self.panes.open.insert(parent);
                    self.panes.closed_ws = false;
                    if let Some(id) = self.selection {
                        self.panes.rename =
                            Some((id, self.model.name(id).unwrap_or_default().into(), true))
                    }
                }
                Err(e) => self.panes.error(e.to_string()),
            }
            self.panes.insert = None;
        } else if !first
            && (area.response.clicked_elsewhere()
                || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
        {
            self.panes.insert = None
        }
    }
    pub(super) fn explorer(&mut self, ui: &mut Ui) {
        ui.add(
            TextEdit::singleline(&mut self.query)
                .hint_text(tr("Search"))
                .desired_width(f32::INFINITY),
        );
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
                    .vertical_scroll_offset((i as f32 * 20. - ui.available_height() * 0.5).max(0.));
            }
        }
        scroll.show_rows(ui, 20., self.panes.rows.len(), |ui, range| {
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
                        egui::vec2(ui.available_width(), 20.),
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
                            2.,
                            if self.selection == Some(id) {
                                Color32::from_rgb(39, 69, 126)
                            } else {
                                theme::RAISED
                            },
                        );
                    }
                    let x = row.left() + if search { 0. } else { depth as f32 * 14. };
                    let y = row.center().y;
                    if !search && !self.model.children(id).is_empty() {
                        let arrow = egui::pos2(x + 8., y);
                        let points = if opened {
                            [(-3., -1.5), (0., 1.5), (3., -1.5)]
                        } else {
                            [(-1.5, -3.), (1.5, 0.), (-1.5, 3.)]
                        };
                        ui.painter().add(egui::Shape::line(
                            points
                                .into_iter()
                                .map(|(dx, dy)| arrow + egui::vec2(dx, dy))
                                .collect(),
                            egui::Stroke::new(1., Color32::LIGHT_GRAY),
                        ));
                        if ui
                            .interact(
                                egui::Rect::from_center_size(arrow, egui::vec2(15., 19.)),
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
                            theme::TEXT,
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
                                egui::pos2(row.right() - 11., y),
                                egui::Vec2::splat(19.),
                            );
                            if ui.put(plus, egui::Button::new("+")).clicked() {
                                self.insert_at(id, egui::pos2(row.right() - 241., row.bottom()))
                            }
                        }
                    }
                }
            }
        });
    }
    pub(super) fn properties(&mut self, ui: &mut Ui) {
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
    fn changed(&mut self, r: std::result::Result<(), purna_core::CoreError>) {
        match r {
            Ok(()) => self.session.dirty = true,
            Err(e) => self.panes.error(e.to_string()),
        }
    }
    fn import_mesh(&mut self) -> Result<()> {
        let path = std::path::Path::new(self.panes.mesh_path.trim().trim_matches('"'));
        let mesh = purna_render::import::load(path)?;
        let mut next = self.model.clone();
        let id = next.create(C::MeshPart, next.service(C::Workspace))?;
        next.set_name(
            id,
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("MeshPart"),
        )?;
        next.set_geometry(id, mesh.vertices.into())?;
        next.set_property(id, "Size", Value::Vector3(mesh.size))?;
        self.viewport.camera.place(&mut next, id, None)?;
        self.show_new(id, next.service(C::Workspace));
        self.model = next;
        self.selection = Some(id);
        self.session.dirty = true;
        Ok(())
    }
    pub(super) fn assets(&mut self, ui: &mut Ui) {
        ui.add(
            TextEdit::singleline(&mut self.panes.mesh_path).hint_text("Path to OBJ, GLB or glTF"),
        );
        if ui.button("Import MeshPart").clicked() {
            let result = self.import_mesh();
            self.result(result);
        }
        ui.separator();
        ui.label("Project assets");
        ScrollArea::vertical().show(ui, |ui| {
            for path in ["assets/brand", "assets/icons"] {
                if let Ok(files) = std::fs::read_dir(path) {
                    for file in files.flatten() {
                        let name = file.file_name().to_string_lossy().to_string();
                        if ui.button(&name).on_hover_text("Copy asset path").clicked() {
                            ui.ctx().copy_text(file.path().display().to_string())
                        }
                    }
                } else {
                    ui.weak(format!("{path} unavailable"));
                }
            }
        });
    }
    pub(super) fn output(&mut self, ui: &mut Ui) {
        let s = &mut self.panes;
        if s.start.is_none() {
            s.info("Purna Engine Studio ready")
        }
        let contexts = ["All Contexts", "Studio", "Server", "Client"];
        ui.horizontal(|ui| {
            for (index, opts) in [
                (&mut s.level, ["All Messages", "Info", "Warnings", "Errors"]),
                (&mut s.context, contexts),
            ] {
                egui::ComboBox::from_id_salt(opts[0])
                    .selected_text(opts[*index])
                    .show_ui(ui, |ui| {
                        for (i, label) in opts.into_iter().enumerate() {
                            ui.selectable_value(index, i, label);
                        }
                    });
            }
            ui.checkbox(&mut s.wrap, "Wrap");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("🗑").on_hover_text("Clear output").clicked() {
                    s.log.clear()
                }
                ui.add(
                    TextEdit::singleline(&mut self.filter)
                        .hint_text("Filter…")
                        .desired_width(175.),
                );
            });
        });
        let max = (ui.available_height() - if self.bar.command { 27. } else { 0. }).max(1.);
        let q = self.filter.to_lowercase();
        ui.allocate_ui(egui::vec2(ui.available_width(), max), |ui| {
            ScrollArea::new([!s.wrap, true])
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .max_height(max)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    for (time, ctx, level, msg, repeats) in &s.log {
                        if (s.context != 0 && contexts[s.context] != *ctx)
                            || (s.level != 0 && *level != s.level && !(s.level == 1 && *level == 4))
                            || !msg.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        let color = match level {
                            2 => Color32::GOLD,
                            3 => Color32::LIGHT_RED,
                            1 => Color32::LIGHT_BLUE,
                            _ => theme::TEXT,
                        };
                        ui.horizontal_top(|ui| {
                            if *repeats > 1 {
                                ui.weak(format!("×{repeats}"));
                            } else {
                                ui.add_space(12.);
                            }
                            ui.label(RichText::new(format!("{time:>8.3}")).monospace().weak());
                            ui.label(
                                RichText::new(format!("{ctx:<6}"))
                                    .monospace()
                                    .color(Color32::LIGHT_BLUE),
                            );
                            let text =
                                egui::Label::new(RichText::new(msg).monospace().color(color));
                            ui.add(if s.wrap { text.wrap() } else { text.extend() });
                        });
                    }
                });
        });
        if self.bar.command {
            ui.horizontal(|ui| {
                let r = ui.add(
                    TextEdit::singleline(&mut s.cmd)
                        .desired_width((ui.available_width() - 55.).max(10.))
                        .hint_text("Luau Command Bar • Enter to execute"),
                );
                if (ui.button("Run").clicked()
                    || r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    && !s.cmd.trim().is_empty()
                {
                    let cmd = std::mem::take(&mut s.cmd);
                    match purna_script::Runtime::new() {
                        Ok(mut vm) => {
                            let before = self.model.clone();
                            for m in vm.run(&mut self.model, None, &cmd) {
                                match m {
                                    Message::Print(s1) => s.push("Studio", 4, s1),
                                    Message::Warn(w) => s.push("Studio", 2, w),
                                    Message::Error(e) => s.error(e),
                                }
                            }
                            self.session.dirty |=
                                !purna_core::Patch::between(before, &self.model).is_empty();
                            self.selection =
                                self.selection.filter(|&id| self.model.class(id).is_some());
                        }
                        Err(e) => s.error(e.to_string()),
                    }
                    r.request_focus()
                }
            });
        }
    }
}
fn edit_value(ui: &mut Ui, name: &str, kind: &PropKind, value: &mut Value) -> bool {
    match (kind, value) {
        (PropKind::Bool(_), Value::Bool(b)) => ui.checkbox(b, "").changed(),
        (PropKind::Number(_), Value::Number(n)) => {
            if let Some(spec) = purna_core::schema::LAYOUT
                .slider
                .iter()
                .find(|a| a.property == name)
            {
                ui.add(
                    egui::DragValue::new(n)
                        .speed(spec.step)
                        .range(spec.min..=spec.max)
                        .clamp_existing_to_range(false),
                )
                .changed()
            } else {
                ui.add(egui::DragValue::new(n).speed(0.1)).changed()
            }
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn insert_filters_and_orders() {
        assert_eq!(
            options(C::ServerScriptService, "sc"),
            [C::Script, C::LocalScript, C::ModuleScript]
        );
        assert!(options(C::Camera, "").is_empty());
        let all = options(C::Workspace, "");
        assert!(all[3..].windows(2).all(|w| w[0].name() < w[1].name()));
    }
    #[test]
    fn child_names_are_scoped() -> Result<()> {
        let mut e = Editor::default();
        let p = e.model.service(C::ServerStorage);
        e.add(p, C::Folder)?;
        e.add(p, C::Folder)?;
        assert_eq!(e.model.child(p, "Folder2"), e.selection);
        assert!(e.session.dirty);
        Ok(())
    }
    #[test]
    fn opens_existing_avatar_once() {
        let mut e = Editor::default();
        let mut dock = layout();
        for _ in 0..2 {
            e.open_starter("Avatar");
            e.sync_tabs(&mut dock);
        }
        assert_eq!(dock.iter_all_tabs().count(), 5);
        assert!(
            matches!(e.model.property(e.selection.unwrap(),"Source"),Some(Value::Text(s)) if s.contains("LowerTorso"))
        );
        assert!(!e.session.dirty);
    }
    #[test]
    fn warn_dedup_preserves_context() {
        let mut p = Panes::default();
        for context in ["Server", "Server", "Client"] {
            p.push(context, 2, "notice".into())
        }
        assert_eq!(p.log.len(), 2);
    }
}
#[cfg(test)]
mod interactions {
    use super::*;
    fn input(
        ctx: &egui::Context,
        editor: &mut Editor,
        dock: &mut DockState<Panel>,
        events: Vec<egui::Event>,
    ) {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1440., 810.),
                )),
                events,
                ..Default::default()
            },
            |ctx| editor.frame(ctx, dock),
        );
    }
    fn enter() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }
    #[test]
    fn insert_by_keyboard_then_rename() -> Result<()> {
        let mut e = Editor::default();
        let mut dock = layout();
        let ctx = egui::Context::default();
        theme::apply(&ctx, false);
        let parent = e.model.service(C::ServerScriptService);
        e.insert_at(parent, egui::pos2(1175., 350.));
        for _ in 0..3 {
            input(&ctx, &mut e, &mut dock, vec![])
        }
        input(
            &ctx,
            &mut e,
            &mut dock,
            vec![egui::Event::Text("module".into())],
        );
        assert_eq!(e.panes.search, "module");
        input(&ctx, &mut e, &mut dock, vec![enter()]);
        let id = e.selection.ok_or("missing child")?;
        assert_eq!(e.model.class(id), Some(C::ModuleScript));
        assert_eq!(e.model.parent(id), Some(parent));
        assert!(e.panes.rename.is_some());
        input(&ctx, &mut e, &mut dock, vec![]);
        input(
            &ctx,
            &mut e,
            &mut dock,
            vec![egui::Event::Text("Test".into()), enter()],
        );
        assert!(e.model.name(id).is_some_and(|name| name.contains("Test")));
        Ok(())
    }
    #[test]
    fn script_input_persists_without_output_spam() -> Result<()> {
        let mut e = Editor::default();
        let mut dock = layout();
        let ctx = egui::Context::default();
        theme::apply(&ctx, false);
        e.open_starter("Avatar");
        let id = e.selection.ok_or("Avatar")?;
        assert_eq!(e.model.class(id), Some(C::ModuleScript));
        for _ in 0..3 {
            input(&ctx, &mut e, &mut dock, vec![])
        }
        let pos = egui::pos2(85., 138.);
        for pressed in [true, false] {
            input(
                &ctx,
                &mut e,
                &mut dock,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        input(
            &ctx,
            &mut e,
            &mut dock,
            vec![egui::Event::Text("@@@".into())],
        );
        assert!(e.session.dirty);
        input(&ctx, &mut e, &mut dock, vec![]);
        assert_eq!(
            e.panes
                .log
                .iter()
                .filter(|entry| entry.3.starts_with("Avatar:1 "))
                .count(),
            0
        );
        let mut restored = Editor {
            model: DataModel::from_purna(&e.model.to_purna()?)?,
            ..Default::default()
        };
        restored.open_starter("Avatar");
        assert!(
            matches!(restored.model.property(restored.selection.ok_or("script missing")?,"Source"),Some(Value::Text(s)) if s.contains("@@@"))
        );
        Ok(())
    }
}
