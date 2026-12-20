use crate::{
    state::{Tool, UiState},
    sync::transform,
};
use bevy::prelude::*;
use bevy_egui::egui::{self, Color32, Pos2, Stroke, Ui};
use purna_core::{ClassName, DataModel, InstanceId, Value};

pub struct Drag {
    origin: Pos2,
    axis: usize,
    screen: egui::Vec2,
    world: Vec3,
    objects: Vec<(InstanceId, Transform)>,
    tool: Tool,
}
fn hit(t: Transform, ray: Ray3d) -> Option<f32> {
    let rot = t.rotation.inverse();
    let o = rot * (ray.origin - t.translation);
    let dir = rot * *ray.direction;
    let half = t.scale * 0.5;
    let (mut near, mut far) = (0f32, f32::INFINITY);
    for i in 0..3 {
        if dir[i].abs() < 1e-7 {
            if o[i].abs() > half[i] {
                return None;
            }
            continue;
        }
        let a = (-half[i] - o[i]) / dir[i];
        let b = (half[i] - o[i]) / dir[i];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some(near)
}
fn snap(v: f32, n: f32) -> f32 {
    if n > 0. {
        (v / n).round() * n
    } else {
        v
    }
}
fn update(d: &mut DataModel, drag: &Drag, p: Pos2, linear: f32, angle: f32) {
    let distance = (p - drag.origin).dot(drag.screen) / drag.screen.length_sq().max(0.01);
    let delta = snap(distance, linear);
    for &(id, t) in &drag.objects {
        if d.locked(id) {
            continue;
        }
        let (key, v) = match drag.tool {
            Tool::Scale => {
                let mut size = t.scale;
                size[drag.axis] = (size[drag.axis] + delta).max(0.05);
                ("Size", size)
            }
            Tool::Rotate => {
                let r = Quat::from_axis_angle(drag.world, snap(distance * 15., angle).to_radians())
                    * t.rotation;
                let (x, y, z) = r.to_euler(EulerRot::XYZ);
                (
                    "Rotation",
                    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees()),
                )
            }
            _ => ("Position", t.translation + drag.world * delta),
        };
        let _ = d.set_property(id, key, Value::Vector3(v.to_array()));
    }
}
pub fn draw(ui: &mut Ui, s: &mut UiState, d: &mut DataModel, cam: &Camera, pose: &GlobalTransform) {
    if s.actions.testing() || s.actions.dialog.is_some() {
        s.drag = None;
        return;
    }
    let rect = ui.max_rect();
    let response = ui.interact(rect, ui.id().with("world"), egui::Sense::click_and_drag());
    let pointer = response.interact_pointer_pos();
    let paint = ui.painter().with_clip_rect(rect);
    let project = |p: Vec3| {
        cam.world_to_viewport(pose, p)
            .ok()
            .map(|v| egui::pos2(v.x, v.y))
    };
    let current = s.selection.filter(|&i| d.property(i, "Position").is_some());
    if current != s.multi_owner {
        s.others.clear();
        s.multi_owner = current;
    }
    let ids: Vec<_> = current
        .into_iter()
        .chain(s.others.iter().copied())
        .filter(|&i| d.class(i).is_some())
        .collect();
    for &id in &ids {
        let t = transform(d, id);
        let corners = [-1., 1.];
        for i in 0..3 {
            for a in corners {
                for b in corners {
                    let mut c = Vec3::ZERO;
                    c[(i + 1) % 3] = a * 0.5;
                    c[(i + 2) % 3] = b * 0.5;
                    c[i] = -0.5;
                    let p = project(t.transform_point(c));
                    c[i] = 0.5;
                    if let (Some(start), Some(end)) = (p, project(t.transform_point(c))) {
                        paint.line_segment(
                            [start, end],
                            Stroke::new(1.4, Color32::from_rgb(51, 179, 255)),
                        );
                    }
                }
            }
        }
    }
    let mut handle = None;
    if let Some(id) = current.filter(|i| !d.locked(*i) && s.tool != Tool::Select) {
        let t = transform(d, id);
        if let Some(center) = project(t.translation) {
            for (i, color) in [
                Color32::from_rgb(240, 70, 73),
                Color32::from_rgb(75, 207, 109),
                Color32::from_rgb(65, 134, 246),
            ]
            .into_iter()
            .enumerate()
            {
                let axis = Vec3::AXES[i];
                let world = if s.local_space || s.tool == Tool::Scale {
                    t.rotation * axis
                } else {
                    axis
                };
                let Some(end) = project(t.translation + world) else {
                    continue;
                };
                let screen = end - center;
                if screen.length() < 0.1 {
                    continue;
                }
                let tip = center + screen.normalized() * 68.;
                let hover = pointer
                    .or_else(|| response.hover_pos())
                    .is_some_and(|p| p.distance(tip) < 11.);
                paint.line_segment([center, tip], Stroke::new(2., color));
                paint.circle_filled(tip, if hover { 10. } else { 8. }, color);
                paint.text(
                    tip,
                    egui::Align2::CENTER_CENTER,
                    ["X", "Y", "Z"][i],
                    egui::FontId::monospace(11.),
                    Color32::WHITE,
                );
                if response.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(origin) = ui
                        .input(|i| i.pointer.press_origin())
                        .filter(|p| p.distance(tip) < 12.)
                    {
                        handle = Some(Drag {
                            origin,
                            axis: i,
                            screen,
                            world,
                            tool: if s.tool == Tool::Transform {
                                ui.input(|input| {
                                    if input.modifiers.shift {
                                        Tool::Scale
                                    } else if input.modifiers.alt {
                                        Tool::Rotate
                                    } else {
                                        Tool::Move
                                    }
                                })
                            } else {
                                s.tool
                            },
                            objects: ids.iter().map(|&k| (k, transform(d, k))).collect(),
                        });
                    }
                }
            }
        }
    }
    if let Some(drag) = handle {
        s.checkpoint(d);
        s.drag = Some(drag);
    }
    if let (Some(drag), Some(p)) = (&s.drag, pointer) {
        update(
            d,
            drag,
            p,
            if s.snap_move { s.move_snap } else { 0. },
            if s.snap_rotate { s.rotate_snap } else { 0. },
        );
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        s.drag = None;
    }
    if response.clicked() {
        if let Some(ray) =
            pointer.and_then(|p| cam.viewport_to_world(pose, Vec2::new(p.x, p.y)).ok())
        {
            let mut stack = vec![d.service(ClassName::Workspace)];
            let mut nearest = f32::INFINITY;
            let mut target = None;
            while let Some(id) = stack.pop() {
                stack.extend(d.children(id));
                if d.property(id, "Size").is_none()
                    || d.property(id, "Visible") == Some(&Value::Bool(false))
                {
                    continue;
                }
                if let Some(distance) = hit(transform(d, id), ray) {
                    if distance < nearest {
                        target = Some(id);
                        nearest = distance;
                    }
                }
            }
            if ui.input(|i| i.modifiers.shift) && current.is_some() {
                if let Some(id) = target {
                    if current == Some(id) {
                        s.selection = s.others.pop()
                    } else if let Some(i) = s.others.iter().position(|&k| k == id) {
                        s.others.remove(i);
                    } else {
                        s.others.push(id)
                    }
                }
            } else {
                s.others.clear();
                s.selection = target;
            }
            s.multi_owner = s.selection;
        }
    }
}
