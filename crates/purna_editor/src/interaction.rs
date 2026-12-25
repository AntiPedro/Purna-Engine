use super::*;
use purna_core::Patch;
use purna_renderer::{bounds, Vec3};
#[derive(Default)]
pub(super) struct History {
    undo: Vec<(Patch, u64)>,
    redo: Vec<(Patch, u64)>,
    current: u64,
    saved: u64,
    sequence: u64,
    pub extra: Vec<InstanceId>,
    clipboard: Option<(InstanceId, purna_core::Subtree)>,

    drag: Option<(usize, egui::Pos2, Vec3, &'static str)>,
}
impl Editor {
    pub(super) fn checkpoint(&mut self) {
        let patch = self.model.end_edit();
        if patch.is_empty() {
            return;
        }
        let h = &mut self.history;
        h.undo.push((patch, h.current));
        if h.undo.len() > 128 {
            h.undo.remove(0);
        }
        h.redo.clear();
        h.sequence += 1;
        h.current = h.sequence;
        self.session.dirty = h.saved != h.current;
    }
    pub(super) fn new_unsaved_project(&mut self) {
        self.history.saved = u64::MAX;
        self.session.dirty = true;
    }
    pub(super) fn mark_saved(&mut self) {
        self.checkpoint();
        self.history.saved = self.history.current;
    }
    fn undo(&mut self, redo: bool) {
        let h = &mut self.history;
        let (from, to) = if redo {
            (&mut h.redo, &mut h.undo)
        } else {
            (&mut h.undo, &mut h.redo)
        };
        if let Some((mut patch, rev)) = from.pop() {
            patch.apply(&mut self.model);
            to.push((patch, h.current));
            h.current = rev;
            self.session.dirty = h.saved != rev;
            self.selection = self.selection.filter(|&i| self.model.class(i).is_some());
            h.extra.clear();
        }
    }
    pub(super) fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let ctrl = |key| ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, key));
        if ctrl(Key::Z) {
            self.undo(false)
        }
        if ctrl(Key::Y) {
            self.undo(true)
        }
        self.model.begin_edit();
        if ctx.input(|i| i.key_pressed(Key::F2)) {
            self.rename_selected();
        }
        for (key, action) in [(Key::G, "Group"), (Key::U, "Ungroup")] {
            if ctrl(key) {
                let r = self.model_action(action);
                self.result(r);
            }
        }
        if ctrl(Key::A) {
            let ws = self.model.service(C::Workspace);
            self.select_children(ws);
        }
        for (key, action) in [(Key::C, "Copy"), (Key::X, "Cut"), (Key::V, "Paste")] {
            if ctrl(key) {
                let result = self.clipboard(action);
                self.result(result);
            }
        }
    }
    fn select_children(&mut self, id: InstanceId) {
        self.history.extra = self.model.children(id).to_vec();
        self.selection = self.history.extra.pop();
    }
    fn clipboard(&mut self, action: &str) -> Result<()> {
        if matches!(action, "Copy" | "Cut") {
            let id = self.selection.ok_or("Select an instance")?;
            let parent = self.model.parent(id).ok_or("Missing parent")?;
            let tree = self.model.copy_subtree(id)?;
            if action == "Cut" {
                self.model_action("Delete")?;
            }
            self.history.clipboard = Some((parent, tree));
        } else if let Some((source, tree)) = &self.history.clipboard {
            let parent = if action == "Paste Into" {
                self.selection.ok_or("Select a parent")?
            } else if self.model.class(*source).is_some() {
                *source
            } else {
                self.model.service(C::Workspace)
            };
            let id = self.model.paste_subtree(parent, tree)?;
            self.viewport.camera.place(&mut self.model, id, None)?;
            self.select(Some(id), false);
            self.show_new(id, parent);
            self.session.dirty = true;
        }
        Ok(())
    }
    pub(super) fn object_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(166.);
        if ui.button("Insert Object…").clicked() {
            self.insert_at(
                self.selection
                    .unwrap_or_else(|| self.model.service(C::Workspace)),
                ui.next_widget_position(),
            );
            ui.close_menu();
        }
        if self.history.clipboard.is_some() {
            for name in ["Paste", "Paste Into"] {
                if ui.button(name).clicked() {
                    let result = self.clipboard(name);
                    self.result(result);
                    ui.close_menu();
                }
            }
        }
        if let Some(id) = self.selection {
            if ui.button("Zoom To                 F").clicked() {
                self.viewport.camera.frame(&self.model, id);
                ui.close_menu();
            }
            if ui.button("Copy Path").clicked() {
                let mut names = Vec::new();
                let mut cursor = Some(id);
                while let Some(node) = cursor {
                    if node == self.model.root() {
                        break;
                    }
                    names.push(self.model.name(node).unwrap_or_default());
                    cursor = self.model.parent(node);
                }
                names.reverse();
                ui.ctx().copy_text(names.join("."));
                ui.close_menu();
            }
            if !self.model.children(id).is_empty() && ui.button("Select Children").clicked() {
                self.select_children(id);
                ui.close_menu();
            }
            if self.model.class(id).is_some_and(C::is_service) {
                return;
            }
            ui.separator();
            for (action, label) in [
                ("Cut", "Cut                   Ctrl+X"),
                ("Copy", "Copy                 Ctrl+C"),
            ] {
                if ui.button(label).clicked() {
                    let result = self.clipboard(action);
                    self.result(result);
                    ui.close_menu();
                }
            }
            if ui.button("Rename                  F2").clicked() {
                self.rename_selected();
                ui.close_menu();
            }
            for action in ["Duplicate", "Delete", "Group", "Ungroup", "Anchor", "Lock"] {
                if ui.button(action).clicked() {
                    let result = self.model_action(action);
                    self.result(result);
                    ui.close_menu();
                }
            }
        }
    }
    fn rename_selected(&mut self) {
        if let Some(id) = self
            .selection
            .filter(|&i| !self.model.class(i).is_none_or(C::is_service))
        {
            self.panes.rename =
                Some((id, self.model.name(id).unwrap_or_default().to_owned(), true));
        }
    }
    pub(super) fn select(&mut self, id: Option<InstanceId>, add: bool) {
        let list = &mut self.history.extra;
        if !add {
            list.clear();
            self.selection = id;
            return;
        }
        let Some(id) = id else { return };
        if self.selection == Some(id) {
            self.selection = list.pop()
        } else if let Some(i) = list.iter().position(|&v| v == id) {
            list.remove(i);
        } else if let Some(old) = self.selection.replace(id) {
            list.push(old)
        }
    }
    pub(super) fn interact_scene(&mut self, ui: &Ui, rect: egui::Rect, r: &egui::Response) {
        let cam = self.viewport.camera;
        let vp = cam.matrix(rect.aspect_ratio());
        let paint = ui.painter_at(rect);
        let project = |p: Vec3| {
            let n = vp.project_point3(p);
            rect.center() + egui::vec2(n.x * rect.width(), -n.y * rect.height()) * 0.5
        };
        let mods = ui.input(|i| i.modifiers);
        let add = mods.ctrl || mods.shift;
        if (r.clicked() || r.secondary_clicked()) && !mods.alt {
            if let Some(p) = r.interact_pointer_pos() {
                let xy = (p - rect.center()) / rect.size() * 2.;
                let dir = (vp.inverse().project_point3(Vec3::new(xy.x, -xy.y, 0.5)) - cam.eye)
                    .normalize();
                let hit = self
                    .viewport
                    .pick(&self.model, cam.eye, dir)
                    .map(|(id, _)| id)
                    .filter(|&id| !self.model.locked(id));
                self.select(hit, add);
            }
        }
        r.context_menu(|ui| self.object_menu(ui));
        let start = ui.input(|i| i.pointer.press_origin());
        let pointer = r.interact_pointer_pos();
        let primary = egui::PointerButton::Primary;
        for id in self
            .selection
            .into_iter()
            .chain(self.history.extra.iter().copied())
        {
            let Some((center, h)) = bounds(&self.model, id) else {
                continue;
            };
            let corner = |i: usize| {
                center
                    + Vec3::new(
                        if i & 1 == 0 { -h.x } else { h.x },
                        if i & 2 == 0 { -h.y } else { h.y },
                        if i & 4 == 0 { -h.z } else { h.z },
                    )
            };
            let screen = |n: Vec3| {
                rect.center() + egui::vec2(n.x * rect.width(), -n.y * rect.height()) * 0.5
            };
            let color = Color32::from_rgb(36, 157, 255);
            for i in 0..8 {
                let a = corner(i);
                if let Some([n, _]) = purna_renderer::clip_line(vp, a, a) {
                    paint.circle_filled(screen(n), 2., color);
                }
                for bit in [1, 2, 4] {
                    if i & bit == 0 {
                        if let Some(points) = purna_renderer::clip_line(vp, a, corner(i | bit)) {
                            paint.line_segment(points.map(screen), (1.25, color));
                        }
                    }
                }
            }
        }
        if let Some(id) = self
            .selection
            .filter(|&i| !self.model.locked(i) && self.bar.tool != "Select")
        {
            if let Some((center, _)) = bounds(&self.model, id)
                .filter(|(p, _)| purna_renderer::clip_line(vp, *p, *p).is_some())
            {
                let origin = project(center);
                for (axis, color) in [
                    Color32::from_rgb(242, 69, 61),
                    Color32::from_rgb(33, 198, 98),
                    Color32::from_rgb(44, 114, 250),
                ]
                .into_iter()
                .enumerate()
                {
                    let direction =
                        purna_renderer::axis(&self.model, id, axis, self.bar.space == "Local");
                    let Some([_, end_ndc]) =
                        purna_renderer::clip_line(vp, center, center + direction)
                    else {
                        continue;
                    };
                    let unit = rect.center()
                        + egui::vec2(end_ndc.x * rect.width(), -end_ndc.y * rect.height()) * 0.5
                        - origin;
                    if unit.length() < 0.1 {
                        continue;
                    }
                    let end = origin + unit.normalized() * 75.;
                    paint.line_segment([origin, end], (3., color));
                    paint.circle_filled(end, 6., color);
                    if r.drag_started_by(primary) && !mods.alt {
                        if let Some(p) = start.filter(|p| p.distance(end) < 14.) {
                            let key = match self.bar.tool {
                                "Rotate" => "Rotation",
                                "Scale" => "Size",
                                "Transform" if mods.shift => "Size",
                                "Transform" if mods.ctrl => "Rotation",
                                _ => "Position",
                            };
                            if let Some(Value::Vector3(v)) = self.model.property(id, key) {
                                self.history.drag = Some((axis, p, Vec3::from(*v), key));
                            }
                        }
                    }
                    if let Some((_, p, initial, key)) =
                        self.history.drag.filter(|(a, ..)| *a == axis)
                    {
                        if let Some(pos) = pointer {
                            let angle = usize::from(key == "Rotation");
                            let mut amount = (pos - p).dot(unit.normalized());
                            if angle == 0 {
                                amount /= unit.length();
                            }
                            if self.bar.snap[angle] {
                                let step = self.bar.steps[angle].max(0.001);
                                amount = (amount / step).round() * step;
                            }
                            let mut value = initial;
                            if key == "Position" {
                                value += direction * amount;
                            } else {
                                value[axis] += amount;
                                if key == "Size" {
                                    value[axis] = value[axis].max(0.05)
                                }
                            }
                            match self
                                .model
                                .set_property(id, key, Value::Vector3(value.to_array()))
                            {
                                Ok(()) => self.session.dirty = true,
                                Err(e) => self.panes.error(e.to_string()),
                            }
                        }
                    }
                }
            }
        }
        if self.history.drag.is_none() && !mods.alt && r.dragged_by(primary) {
            if let (Some(a), Some(b)) = (start, pointer) {
                let area = egui::Rect::from_two_pos(a, b);
                paint.rect_filled(area, 0., Color32::from_rgba_unmultiplied(50, 145, 255, 48));
                if !add {
                    self.select(None, false)
                }
                let mut stack = vec![self.model.service(C::Workspace)];
                while let Some(id) = stack.pop() {
                    stack.extend_from_slice(self.model.children(id));
                    if let Some((p, _)) = bounds(&self.model, id) {
                        if !self.model.locked(id)
                            && !matches!(
                                self.model.property(id, "Visible"),
                                Some(Value::Bool(false))
                            )
                            && (0.0..1.).contains(&vp.project_point3(p).z)
                            && area.contains(project(p))
                            && self.selection != Some(id)
                            && !self.history.extra.contains(&id)
                        {
                            self.select(Some(id), true)
                        }
                    }
                }
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.history.drag = None;
        }
    }
}
#[test]
fn history_restores_saved_revision() -> Result<()> {
    let mut e = Editor::default();
    e.model.begin_edit();
    e.insert(C::Part)?;
    let id = e.selection.ok_or("missing")?;
    e.checkpoint();
    e.undo(false);
    assert!(!e.session.dirty);
    assert!(e.model.class(id).is_none());
    e.undo(true);
    assert!(e.session.dirty);
    assert_eq!(e.model.class(id), Some(C::Part));
    Ok(())
}

#[test]
fn undo_to_new_project_still_needs_save() -> Result<()> {
    let mut e = Editor::default();
    e.request(Pending::Template(0))?;
    e.model.begin_edit();
    e.insert(C::Part)?;
    e.checkpoint();
    e.undo(false);
    assert!(e.session.dirty);
    e.request(Pending::Close)?;
    assert!(matches!(e.session.pending, Some(Pending::Close)));
    Ok(())
}
