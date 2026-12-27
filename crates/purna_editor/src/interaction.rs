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
    clipboard: Vec<(InstanceId, purna_core::Subtree)>,

    drag: Option<AxisDrag>,
    ring: Option<Ring>,
    scale_span: f32,
    delta: f32,
    drag_input: (f32, f32),
    fine: bool,
    free: bool,
    brush_last: Option<Vec3>,
    pub(super) gui_captured: bool,
    pub(super) gui_drag: Vec<(InstanceId, [f32; 4])>,
    /// Canvas rectangle of the grabbed object when the drag began, and its snap correction.
    pub(super) gui_start: Option<[f32; 4]>,
    pub(super) gui_shift: [f32; 2],
}
#[derive(Clone, Copy)]
struct Ring {
    center: egui::Pos2,
    u: egui::Vec2,
    v: egui::Vec2,
    last: f32,
    total: f32,
}
impl Ring {
    fn angle(&self, p: egui::Pos2) -> f32 {
        let d = p - self.center;
        let sign = self.u.rot90().dot(self.v).signum();
        (self.u.rot90().dot(d) * sign).atan2(d.rot90().dot(self.v) * sign)
    }
    fn advance(&mut self, p: egui::Pos2) -> f32 {
        if p.distance(self.center) > 4. {
            let a = self.angle(p);
            let diff = a - self.last;
            self.total += diff.sin().atan2(diff.cos());
            self.last = a;
        }
        self.total.to_degrees()
    }
}
#[derive(Clone, Copy)]
struct Handle {
    axis: usize,
    key: &'static str,
    unit: egui::Vec2,
    direction: Vec3,
    ring: Option<Ring>,
}
fn segment_gap(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let line = b - a;
    p.distance(a + line * ((p - a).dot(line) / line.length_sq().max(0.0001)).clamp(0., 1.))
}
struct AxisDrag {
    axis: usize,
    start: egui::Pos2,
    unit: egui::Vec2,
    direction: Vec3,
    key: &'static str,
    targets: Vec<(InstanceId, Vec3)>,
    pivot: Vec3,
    positions: Vec<(InstanceId, Vec3)>,
}
fn edit_bounds(m: &DataModel, id: InstanceId) -> Option<(Vec3, Vec3)> {
    if matches!(m.class(id), Some(C::SpotLight | C::PointLight | C::Camera)) {
        let Some(Value::Vector3(p)) = m.property(id, "Position") else {
            return None;
        };
        let parent = m
            .parent(id)
            .and_then(|i| bounds(m, i))
            .map_or(Vec3::ZERO, |b| b.0);
        return Some((parent + Vec3::from(*p), Vec3::splat(0.3)));
    }
    bounds(m, id)
}
impl Editor {
    pub(super) fn selected(&self, id: InstanceId) -> bool {
        self.selection == Some(id) || self.history.extra.contains(&id)
    }
    pub(super) fn selection_roots(&self) -> Vec<InstanceId> {
        let selected: std::collections::HashSet<_> = self
            .selection
            .into_iter()
            .chain(self.history.extra.iter().copied())
            .collect();
        self.selection
            .into_iter()
            .chain(self.history.extra.iter().copied())
            .filter(|&id| {
                let mut cursor = self.model.parent(id);
                while let Some(p) = cursor {
                    if selected.contains(&p) {
                        return false;
                    }
                    cursor = self.model.parent(p);
                }
                self.model.class(id).is_some()
            })
            .collect()
    }
    fn transform_targets(&self, key: &str) -> Vec<(InstanceId, Vec3)> {
        let mut stack = self.selection_roots();
        let mut targets = Vec::new();
        while let Some(id) = stack.pop() {
            if self.model.locked(id) {
                continue;
            }
            if matches!(self.model.class(id), Some(C::Model | C::Folder)) {
                stack.extend_from_slice(self.model.children(id));
                continue;
            }
            if let Some(Value::Vector3(v)) = self.model.property(id, key) {
                targets.push((id, Vec3::from(*v)));
            }
        }
        targets
    }
    fn group_center(&self) -> Option<Vec3> {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for (id, _) in self.transform_targets("Position") {
            if let Some((p, h)) = edit_bounds(&self.model, id) {
                lo = lo.min(p - h);
                hi = hi.max(p + h);
            }
        }
        lo.is_finite().then_some((lo + hi) * 0.5)
    }
    fn update_drag(&mut self, pos: egui::Pos2) {
        let Some(d) = &self.history.drag else { return };
        let angle = usize::from(d.key == "Rotation");
        let mut amount = (pos - d.start).dot(d.unit.normalized());
        if let Some(ring) = &mut self.history.ring {
            amount = ring.advance(pos);
        } else if angle == 0 {
            amount /= d.unit.length();
        }
        let (last, applied) = self.history.drag_input;
        let adjusted = applied + (amount - last) * if self.history.fine { 0.1 } else { 1. };
        self.history.drag_input = (amount, adjusted);
        amount = adjusted;
        if self.bar.snap[angle] && !self.history.free && !self.history.fine {
            let step = self.bar.steps[angle].max(0.001);
            amount = (amount / step).round() * step;
        }
        let stretch = d.key == "Size" && self.history.scale_span > 0.;
        let mut factor = 1.;
        if stretch {
            let span = self.history.scale_span;
            let min = d
                .targets
                .iter()
                .map(|(_, s)| s[d.axis])
                .fold(f32::INFINITY, f32::min)
                .max(0.05);
            factor = (1. + amount / span).max(0.05 / min);
            amount = (factor - 1.) * span;
            for &(id, initial) in &d.positions {
                let offset = (initial - d.pivot).dot(d.direction) * (factor - 1.) + amount * 0.5;
                let next = initial + d.direction * offset;
                if let Err(e) =
                    self.model
                        .set_property(id, "Position", Value::Vector3(next.to_array()))
                {
                    self.panes.error(e.to_string());
                    return;
                }
            }
        }
        self.history.delta = amount;
        if d.key == "Rotation" && d.positions.len() > 1 {
            let rotation =
                purna_renderer::glam::Quat::from_axis_angle(d.direction, amount.to_radians());
            for &(id, position) in &d.positions {
                let Some((world, _)) = edit_bounds(&self.model, id) else {
                    continue;
                };
                let Some(Value::Vector3(current)) = self.model.property(id, "Position") else {
                    continue;
                };
                let parent = world - Vec3::from(*current);
                let next = d.pivot + rotation * (parent + position - d.pivot) - parent;
                if let Err(e) =
                    self.model
                        .set_property(id, "Position", Value::Vector3(next.to_array()))
                {
                    self.panes.error(e.to_string());
                    return;
                }
            }
        }
        for &(id, initial) in &d.targets {
            let mut value = initial;
            if d.key == "Position" {
                value += d.direction * amount;
            } else if d.key == "Rotation" {
                use purna_renderer::glam::{EulerRot, Quat};
                let [x, y, z] = initial.to_array().map(f32::to_radians);
                let q = Quat::from_axis_angle(d.direction, amount.to_radians())
                    * Quat::from_euler(EulerRot::XYZ, x, y, z);
                let (x, y, z) = q.to_euler(EulerRot::XYZ);
                value = Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees());
            } else {
                value[d.axis] = if stretch {
                    value[d.axis] * factor
                } else {
                    value[d.axis] + amount
                };
                if d.key == "Size" {
                    value[d.axis] = value[d.axis].max(0.05);
                }
            }
            if let Err(e) = self
                .model
                .set_property(id, d.key, Value::Vector3(value.to_array()))
            {
                self.panes.error(e.to_string());
                break;
            }
            self.session.dirty = true;
        }
    }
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
    pub(super) fn undo(&mut self, redo: bool) {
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
        if !ctx.wants_keyboard_input() && self.play.is_none() && self.history.drag.is_none() {
            for (key, tool) in [
                (Key::Num1, "Select"),
                (Key::Num2, "Move"),
                (Key::Num3, "Scale"),
                (Key::Num4, "Rotate"),
                (Key::Num5, "Transform"),
            ] {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                    self.bar.tool = tool;
                }
            }
        }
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
            let mut copied = vec![];
            for id in self.selection_roots() {
                copied.push((
                    self.model.parent(id).ok_or("Missing parent")?,
                    self.model.copy_subtree(id)?,
                ));
            }
            if copied.is_empty() {
                return Err("Select an instance".into());
            }
            if action == "Cut" {
                self.model_action("Delete")?;
            }
            self.history.clipboard = copied;
        } else if !self.history.clipboard.is_empty() {
            let mut m = self.model.clone();
            let mut pasted = Vec::new();
            for (source, tree) in &self.history.clipboard {
                let parent = if action == "Paste Into" {
                    self.selection.ok_or("Select a parent")?
                } else if m.class(*source).is_some() {
                    *source
                } else {
                    m.service(C::Workspace)
                };
                let id = m.paste_subtree(parent, tree)?;
                self.viewport.camera.place(&mut m, id, None)?;
                pasted.push(id);
            }
            self.model = m;
            self.selection = pasted.pop();
            self.history.extra = pasted;
            if let Some(id) = self.selection {
                if let Some(parent) = self.model.parent(id) {
                    self.show_new(id, parent);
                }
            }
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
        if !self.history.clipboard.is_empty() {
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
    fn terrain_stamp(&mut self, center: Vec3) -> Result<()> {
        use purna_core::terrain;
        let old = terrain::find(&self.model);
        if old.is_some_and(|id| self.model.locked(id)) {
            return Err("Terrain is locked".into());
        }
        let mut grid = old
            .map(|id| terrain::read(&self.model, id))
            .unwrap_or_default();
        let mat = self.bar.terrain_material as u8;
        let radius = self.bar.radius;
        match self.bar.tool {
            "Sculpt" => grid.fill_ball(center.to_array(), radius, Some(mat))?,
            "Carve" => grid.fill_ball(center.to_array(), radius, None)?,
            "Paint terrain" => grid.paint_ball(center.to_array(), radius, mat)?,
            _ => return Ok(()),
        }
        if old.is_none() && grid.is_empty() {
            return Ok(());
        }
        let id = if let Some(id) = old {
            id
        } else {
            self.model
                .create(C::Terrain, self.model.service(C::Workspace))?
        };
        let data = Value::Text(grid.encode());
        if self.model.property(id, "Voxels") != Some(&data) {
            self.model.set_property(id, "Voxels", data)?;
            self.session.dirty = true;
        }
        self.select(Some(id), false);
        Ok(())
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
        if matches!(self.bar.tool, "Sculpt" | "Carve" | "Paint terrain") {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.bar.tool = "Select";
                self.history.brush_last = None;
                return;
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.history.brush_last = None;
            }
            if let Some(pos) = r.hover_pos().filter(|_| !mods.alt) {
                let xy = (pos - rect.center()) / rect.size() * 2.;
                let dir = (vp.inverse().project_point3(Vec3::new(xy.x, -xy.y, 0.5)) - cam.eye)
                    .normalize();
                let plane = -cam.eye.y / dir.y;
                let depth = self.viewport.pick(&self.model, cam.eye, dir).map_or_else(
                    || {
                        if (0.1..500.).contains(&plane) {
                            plane
                        } else {
                            40.
                        }
                    },
                    |(_, depth)| depth,
                );
                let point = cam.eye + dir * depth;
                let radius =
                    (project(point + dir.cross(Vec3::Y).normalize_or_zero() * self.bar.radius)
                        - pos)
                        .length()
                        .clamp(5., 600.);
                paint.circle_stroke(pos, radius, (2., Color32::LIGHT_BLUE));
                if r.clicked()
                    || (r.dragged_by(egui::PointerButton::Primary)
                        && self
                            .history
                            .brush_last
                            .is_none_or(|p| point.distance(p) >= self.bar.radius * 0.35))
                {
                    self.history.brush_last = Some(point);
                    let result = self.terrain_stamp(point);
                    self.result(result);
                }
            }
            return;
        }
        let mut marker_hit = None;
        let mut distance = 12.;
        for &id in &self.viewport.markers {
            if !matches!(self.model.class(id), Some(C::SpotLight | C::PointLight)) {
                continue;
            }
            let Some((p, _)) = edit_bounds(&self.model, id) else {
                continue;
            };
            if purna_renderer::clip_line(vp, p, p).is_none() {
                continue;
            }
            let center = project(p);
            let color = if self.selected(id) {
                Color32::LIGHT_BLUE
            } else {
                Color32::from_rgb(255, 207, 84)
            };
            paint.circle_filled(center, 5., color);
            paint.circle_stroke(center, 9., (1.5, color));
            if self.model.class(id) == Some(C::SpotLight) {
                let dir = -purna_renderer::axis(&self.model, id, 2, true);
                if let Some([_, tip]) = purna_renderer::clip_line(vp, p, p + dir * 2.) {
                    paint.line_segment(
                        [
                            center,
                            rect.center()
                                + egui::vec2(tip.x * rect.width(), -tip.y * rect.height()) * 0.5,
                        ],
                        (2., color),
                    );
                }
            }
            if let Some(point) = r.interact_pointer_pos() {
                let d = point.distance(center);
                if d < distance && !self.model.locked(id) {
                    distance = d;
                    marker_hit = Some(id);
                }
            }
        }
        let start = ui.input(|i| i.pointer.press_origin());
        let grabbed = r.drag_started_by(egui::PointerButton::Primary);
        let cursor = if grabbed || r.clicked() {
            start.or(r.interact_pointer_pos())
        } else {
            r.hover_pos()
        };
        let mut best = 9.;
        let mut hit = None;
        if let Some(id) = self.selection.filter(|_| self.bar.tool != "Select") {
            if let Some(center) = self
                .group_center()
                .filter(|p| purna_renderer::clip_line(vp, *p, *p).is_some())
            {
                let origin = project(center);
                let step = (cam.eye.distance(center) * 0.001).max(0.0001);
                let screen = |axis: Vec3| (project(center + axis * step) - origin) / step;
                let dirs = [0, 1, 2].map(|index| {
                    purna_renderer::axis(&self.model, id, index, self.bar.space == "Local")
                });
                let tool = self.bar.tool;
                let sizing = self.transform_targets("Size");
                let rotatable = !self.transform_targets("Rotation").is_empty();
                let combined = tool == "Transform";
                for (axis, color) in [
                    Color32::from_rgb(246, 76, 74),
                    Color32::from_rgb(41, 212, 117),
                    Color32::from_rgb(63, 140, 255),
                ]
                .into_iter()
                .enumerate()
                {
                    let direction = dirs[axis];
                    let unit = screen(direction);
                    let mut consider = |gap: f32, h: Handle| {
                        if gap < best {
                            best = gap;
                            hit = Some((center, h));
                        }
                        if gap < 8.
                            || self
                                .history
                                .drag
                                .as_ref()
                                .is_some_and(|d| d.axis == axis && d.key == h.key)
                        {
                            Color32::from_rgb(255, 211, 84)
                        } else {
                            color
                        }
                    };
                    if (combined || tool == "Rotate") && rotatable {
                        let u = screen(dirs[(axis + 1) % 3]);
                        let v = screen(dirs[(axis + 2) % 3]);
                        let scale = if combined { 71. } else { 86. }
                            / u.length().max(v.length()).max(0.001);
                        let mut ring = Ring {
                            center: origin,
                            u: u * scale,
                            v: v * scale,
                            last: 0.,
                            total: 0.,
                        };
                        let mut prev = origin + ring.u;
                        for i in 1..=72 {
                            let a = i as f32 * std::f32::consts::TAU / 72.;
                            let next = origin + ring.u * a.cos() + ring.v * a.sin();
                            let p = cursor.unwrap_or(egui::Pos2::ZERO);
                            ring.last = ring.angle(p);
                            let gap = cursor.map_or(f32::INFINITY, |p| segment_gap(p, prev, next));
                            let tint = consider(
                                gap,
                                Handle {
                                    axis,
                                    key: "Rotation",
                                    unit: next - prev,
                                    direction,
                                    ring: (ring.u.rot90().dot(ring.v).abs() > 400.).then_some(ring),
                                },
                            );
                            paint.line_segment([prev, next], (2., tint));
                            prev = next;
                        }
                    }
                    if (combined || tool == "Move") && unit.length() > 0.01 {
                        let dir = unit.normalized();
                        let tip = origin + dir * 98.;
                        let gap = cursor
                            .map_or(f32::INFINITY, |p| segment_gap(p, origin + dir * 15., tip));
                        let tint = consider(
                            gap,
                            Handle {
                                axis,
                                key: "Position",
                                unit,
                                direction,
                                ring: None,
                            },
                        );
                        paint.line_segment([origin, tip - dir * 10.], (3., tint));
                        paint.add(egui::Shape::convex_polygon(
                            vec![
                                tip,
                                tip - dir * 15. + dir.rot90() * 6.,
                                tip - dir * 15. - dir.rot90() * 6.,
                            ],
                            tint,
                            egui::Stroke::NONE,
                        ));
                    }
                    if (combined || tool == "Scale") && !sizing.is_empty() {
                        for sign in [-1., 1.] {
                            let direction = if sizing.len() == 1 {
                                purna_renderer::axis(&self.model, sizing[0].0, axis, true)
                            } else {
                                direction
                            };
                            let unit = screen(direction) * sign;
                            if unit.length() < 0.01 {
                                continue;
                            }
                            let tip = origin + unit.normalized() * if combined { 47. } else { 80. };
                            let gap = cursor.map_or(f32::INFINITY, |p| p.distance(tip) - 7.);
                            let tint = consider(
                                gap,
                                Handle {
                                    axis,
                                    key: "Size",
                                    unit,
                                    direction: direction * sign,
                                    ring: None,
                                },
                            );
                            paint.line_segment([origin, tip], (2., tint));
                            paint.rect_filled(
                                egui::Rect::from_center_size(tip, egui::Vec2::splat(12.)),
                                2.,
                                tint,
                            );
                        }
                    }
                }
                paint.circle_filled(origin, 4., Color32::WHITE);
            }
        }
        if !mods.alt && hit.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if grabbed && !mods.alt {
            if let (Some((pivot, h)), Some(start)) = (hit, start) {
                let targets = self.transform_targets(h.key);
                if !targets.is_empty() {
                    self.history.ring = h.ring;
                    self.history.scale_span = 0.;
                    let mut positions = vec![];
                    if h.key == "Rotation" {
                        positions = self.transform_targets("Position");
                    }
                    if h.key == "Size" {
                        for &(id, size) in &targets {
                            if let Some(Value::Vector3(p)) = self.model.property(id, "Position") {
                                let p = Vec3::from(*p);
                                positions.push((id, p));
                                let width = 2. * (p - pivot).dot(h.direction).abs() + size[h.axis];
                                self.history.scale_span = self.history.scale_span.max(width);
                            }
                        }
                    }
                    self.history.drag_input = (0., 0.);
                    self.history.drag = Some(AxisDrag {
                        axis: h.axis,
                        start,
                        unit: h.unit,
                        direction: h.direction,
                        key: h.key,
                        targets,
                        pivot,
                        positions,
                    });
                }
            }
        }
        if ((r.clicked() && hit.is_none()) || r.secondary_clicked()) && !mods.alt {
            if let Some(p) = r.interact_pointer_pos() {
                let xy = (p - rect.center()) / rect.size() * 2.;
                let dir = (vp.inverse().project_point3(Vec3::new(xy.x, -xy.y, 0.5)) - cam.eye)
                    .normalize();
                let hit = self
                    .viewport
                    .pick(&self.model, cam.eye, dir)
                    .map(|(id, _)| id)
                    .filter(|&id| !self.model.locked(id));
                let hit = marker_hit.or(hit);
                if !(r.secondary_clicked() && hit.is_some_and(|i| self.selected(i))) {
                    self.select(hit, add);
                }
            }
        }
        r.context_menu(|ui| self.object_menu(ui));

        let pointer = r.interact_pointer_pos();
        let primary = egui::PointerButton::Primary;
        for id in self
            .selection
            .into_iter()
            .chain(self.history.extra.iter().copied())
        {
            let Some((center, h)) = edit_bounds(&self.model, id) else {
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
        if let Some(pos) = pointer {
            self.history.fine = mods.shift;
            self.history.free = mods.alt;
            self.update_drag(pos);
            if let Some(d) = &self.history.drag {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                paint.text(
                    pos + egui::vec2(14., -15.),
                    egui::Align2::LEFT_BOTTOM,
                    format!(
                        "{} {} {:+.2}{}",
                        d.key,
                        ["X", "Y", "Z"][d.axis],
                        self.history.delta,
                        match (d.key == "Rotation", mods.shift, mods.alt) {
                            (true, true, _) => "° ×0.1",
                            (false, true, _) => " stud ×0.1",
                            (true, _, true) => "° ALT",
                            (false, _, true) => " stud ALT",
                            (true, ..) => "°",
                            _ => " stud",
                        }
                    ),
                    egui::FontId::monospace(14.),
                    Color32::WHITE,
                );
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
                    if let Some((p, _)) = edit_bounds(&self.model, id) {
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
            self.history.ring = None;
            self.history.scale_span = 0.;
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

#[test]
fn light_and_parts_move_from_their_own_starting_positions() -> Result<()> {
    let mut e = Editor::default();
    let ws = e.model.service(C::Workspace);
    let a = e.model.create(C::Part, ws)?;
    let light = e.model.create(C::SpotLight, ws)?;
    e.model
        .set_property(a, "Position", Value::Vector3([1., 2., 3.]))?;
    e.model
        .set_property(light, "Position", Value::Vector3([4., 5., 6.]))?;
    e.select(Some(a), false);
    e.select(Some(light), true);
    e.bar.snap = [false; 2];
    e.history.drag = Some(AxisDrag {
        axis: 0,
        start: egui::Pos2::ZERO,
        unit: egui::vec2(10., 0.),
        direction: Vec3::X,
        key: "Position",
        pivot: Vec3::ZERO,
        positions: vec![],
        targets: e.transform_targets("Position"),
    });
    e.update_drag(egui::pos2(10., 0.));
    e.update_drag(egui::pos2(20., 0.));
    assert_eq!(
        e.model.property(a, "Position"),
        Some(&Value::Vector3([3., 2., 3.]))
    );
    assert_eq!(
        edit_bounds(&e.model, light).unwrap().0,
        Vec3::new(6., 5., 6.)
    );
    Ok(())
}
#[test]
fn selection_actions_apply_once_per_root() -> Result<()> {
    let mut e = Editor::default();
    let ws = e.model.service(C::Workspace);
    let a = e.model.create(C::Part, ws)?;
    let b = e.model.create(C::Part, ws)?;
    e.select(Some(a), false);
    e.select(Some(b), true);
    e.model_action("Anchor")?;
    assert_eq!(
        e.model.property(a, "Anchored"),
        e.model.property(b, "Anchored")
    );
    e.model_action("Group")?;
    let group = e.selection.unwrap();
    assert_eq!(e.model.children(group).len(), 2);
    e.model_action("Ungroup")?;
    assert_eq!(e.selection_roots().len(), 2);
    e.clipboard("Copy")?;
    e.model_action("Delete")?;
    assert!(e.model.class(a).is_none() && e.model.class(b).is_none());
    e.clipboard("Paste")?;
    assert_eq!(e.selection_roots().len(), 2);
    Ok(())
}

#[test]
fn group_rotation_keeps_center_and_distance() -> Result<()> {
    let mut e = Editor::default();
    let ws = e.model.service(C::Workspace);
    let group = e.model.create(C::Model, ws)?;
    let a = e.model.create(C::Part, group)?;
    let b = e.model.create(C::Part, group)?;
    for (id, x) in [(a, -2.), (b, 2.)] {
        e.model
            .set_property(id, "Position", Value::Vector3([x, 0., 0.]))?;
    }
    e.select(Some(group), false);
    e.history.drag = Some(AxisDrag {
        axis: 2,
        start: egui::Pos2::ZERO,
        unit: egui::vec2(1., 0.),
        direction: Vec3::Z,
        key: "Rotation",
        targets: e.transform_targets("Rotation"),
        pivot: e.group_center().unwrap(),
        positions: e.transform_targets("Position"),
    });
    e.update_drag(egui::pos2(90., 0.));
    assert!((bounds(&e.model, a).unwrap().0 + Vec3::Y * 2.).length() < 0.001);
    assert!((bounds(&e.model, b).unwrap().0 - Vec3::Y * 2.).length() < 0.001);
    Ok(())
}

#[test]
fn terrain_brush_paints_and_undo_restores_existing_cells() -> Result<()> {
    let mut e = Editor::default();
    e.bar.tool = "Sculpt";
    e.terrain_stamp(Vec3::splat(2.))?;
    let id = e.selection.unwrap();
    let before = e.model.property(id, "Voxels").cloned();
    e.model.begin_edit();
    e.bar.tool = "Paint terrain";
    e.bar.terrain_material = 3;
    e.terrain_stamp(Vec3::splat(2.))?;
    assert_ne!(e.model.property(id, "Voxels"), before.as_ref());
    e.model.end_edit().apply(&mut e.model);
    assert_eq!(e.model.property(id, "Voxels"), before.as_ref());
    Ok(())
}

#[test]
fn ring_tracks_rotation_across_angle_wrap() {
    let mut r = Ring {
        center: egui::Pos2::ZERO,
        u: egui::vec2(75., 0.),
        v: egui::vec2(0., -30.),
        last: 0.,
        total: 0.,
    };
    for i in 1..=10 {
        let angle = i as f32 * 45.;
        let p = r.center + r.u * angle.to_radians().cos() + r.v * angle.to_radians().sin();
        assert!((r.advance(p) - angle).abs() < 0.01);
    }
}
#[test]
fn scale_handle_keeps_opposite_edge_fixed_and_scales_group_spacing() -> Result<()> {
    let mut e = Editor::default();
    e.bar.snap = [false; 2];
    let ws = e.model.service(C::Workspace);
    let a = e.model.create(C::Part, ws)?;
    let b = e.model.create(C::Part, ws)?;
    for (id, x) in [(a, -1.), (b, 1.)] {
        e.model
            .set_property(id, "Position", Value::Vector3([x, 0., 0.]))?;
        e.model.set_property(id, "Size", Value::Vector3([2.; 3]))?;
    }
    e.select(Some(a), false);
    e.select(Some(b), true);
    e.history.scale_span = 4.;
    e.history.drag = Some(AxisDrag {
        axis: 0,
        start: egui::Pos2::ZERO,
        unit: egui::vec2(-10., 0.),
        direction: -Vec3::X,
        key: "Size",
        targets: e.transform_targets("Size"),
        positions: e.transform_targets("Position"),
        pivot: Vec3::ZERO,
    });
    e.update_drag(egui::pos2(-20., 0.));
    e.update_drag(egui::pos2(-40., 0.));
    let (p, h) = bounds(&e.model, b).unwrap();
    assert!((p.x + h.x - 2.).abs() < 0.001);
    assert!((p.x - bounds(&e.model, a).unwrap().0.x - 4.).abs() < 0.001);
    Ok(())
}

#[test]
fn fine_drag_only_scales_new_motion() -> Result<()> {
    let mut e = Editor::default();
    let ws = e.model.service(C::Workspace);
    let a = e.model.create(C::Part, ws)?;
    let light = e.model.create(C::SpotLight, ws)?;
    e.model
        .set_property(a, "Position", Value::Vector3([1., 2., 3.]))?;
    e.model
        .set_property(light, "Position", Value::Vector3([4., 5., 6.]))?;
    e.select(Some(a), false);
    e.select(Some(light), true);
    e.bar.snap = [false; 2];
    e.history.drag = Some(AxisDrag {
        axis: 0,
        start: egui::Pos2::ZERO,
        unit: egui::vec2(10., 0.),
        direction: Vec3::X,
        key: "Position",
        pivot: Vec3::ZERO,
        positions: vec![],
        targets: e.transform_targets("Position"),
    });
    e.update_drag(egui::pos2(10., 0.));

    e.history.fine = true;
    e.update_drag(egui::pos2(20., 0.));
    assert!((e.history.delta - 1.1).abs() < 0.001);
    e.history.fine = false;
    e.history.free = true;
    e.bar.snap[0] = true;
    e.bar.steps[0] = 5.;
    e.update_drag(egui::pos2(30., 0.));
    assert!((e.history.delta - 2.1).abs() < 0.001);
    Ok(())
}
