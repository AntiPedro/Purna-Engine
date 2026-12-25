//! Draws StarterGui, BillboardGui and SurfaceGui over the 3D view and feeds Play input to them.
use super::*;
use egui::{pos2, vec2, Pos2, Rect};
use purna_renderer::glam::{EulerRot, Mat4, Quat, Vec3};
use purna_core::gui::{self, Item};

/// How a layer's canvas coordinates reach the screen.
enum Map {
    /// Canvas pixels are screen points relative to the viewport corner.
    Screen(egui::Vec2),
    /// A part face: `origin + right * x + down * y` in world space, then projected.
    Face {
        origin: Vec3,
        right: Vec3,
        down: Vec3,
        vp: Mat4,
        eye: Vec3,
        view: Rect,
    },
}

fn project(vp: Mat4, view: Rect, p: Vec3) -> Option<Pos2> {
    let clip = vp * p.extend(1.);
    if clip.w <= 0.05 {
        return None;
    }
    let n = clip.truncate() / clip.w;
    Some(view.center() + vec2(n.x * view.width(), -n.y * view.height()) * 0.5)
}

impl Map {
    fn to_screen(&self, p: Pos2) -> Pos2 {
        match self {
            Self::Screen(offset) => p + *offset,
            Self::Face {
                origin,
                right,
                down,
                vp,
                view,
                ..
            } => project(*vp, *view, *origin + *right * p.x + *down * p.y).unwrap_or(view.min),
        }
    }
    /// Canvas point under a screen point.
    fn from_screen(&self, p: Pos2) -> Option<[f32; 2]> {
        match self {
            Self::Screen(offset) => {
                let c = p - *offset;
                Some([c.x, c.y])
            }
            Self::Face {
                origin,
                right,
                down,
                vp,
                eye,
                view,
            } => {
                let n = (p - view.center()) / view.size() * 2.;
                let dir = (vp.inverse().project_point3(Vec3::new(n.x, -n.y, 0.5)) - *eye)
                    .normalize_or_zero();
                let normal = right.cross(*down).normalize_or_zero();
                let denom = dir.dot(normal);
                if denom.abs() < 1e-6 {
                    return None;
                }
                let t = (*origin - *eye).dot(normal) / denom;
                if t <= 0. {
                    return None;
                }
                let local = *eye + dir * t - *origin;
                Some([
                    local.dot(*right) / right.length_squared(),
                    local.dot(*down) / down.length_squared(),
                ])
            }
        }
    }
}

struct Layer {
    map: Map,
    items: Vec<Item>,
}

fn part_frame(m: &DataModel, id: InstanceId) -> (Vec3, Quat, Vec3) {
    let p = Vec3::from(gui::vector(m, id, "Position"));
    let [x, y, z] = gui::vector(m, id, "Rotation").map(f32::to_radians);
    let size = Vec3::from(gui::vector(m, id, "Size"));
    (p, Quat::from_euler(EulerRot::XYZ, x, y, z), size)
}

fn surface_layer(
    m: &DataModel,
    id: InstanceId,
    part: InstanceId,
    vp: Mat4,
    eye: Vec3,
    view: Rect,
) -> Option<Layer> {
    let (center, rotation, size) = part_frame(m, part);
    // Order of `FACES`: Right, Top, Back, Left, Bottom, Front.
    let (normal, right, down) = match gui::choice(m, id, "Face", 5) {
        0 => (Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y),
        1 => (Vec3::Y, Vec3::X, Vec3::Z),
        2 => (Vec3::Z, Vec3::X, Vec3::NEG_Y),
        3 => (Vec3::NEG_X, Vec3::Z, Vec3::NEG_Y),
        4 => (Vec3::NEG_Y, Vec3::X, Vec3::NEG_Z),
        _ => (Vec3::NEG_Z, Vec3::NEG_X, Vec3::NEG_Y),
    };
    let half = |axis: Vec3| (axis.abs() * size).element_sum() * 0.5;
    let world_normal = rotation * normal;
    let face = center + world_normal * (half(normal) + 0.01);
    if world_normal.dot(eye - face) <= 0. {
        return None;
    }
    let pps = gui::number(m, id, "PixelsPerStud", 50.).clamp(1., 1000.);
    let canvas = [half(right) * 2. * pps, half(down) * 2. * pps];
    let origin = face - rotation * right * half(right) - rotation * down * half(down);
    let (right, down) = (rotation * right / pps, rotation * down / pps);
    let visible = [[0., 0.], [1., 0.], [0., 1.], [1., 1.]].iter().all(|c| {
        let p = origin + right * canvas[0] * c[0] + down * canvas[1] * c[1];
        project(vp, view, p).is_some()
    });
    visible.then(|| Layer {
        map: Map::Face {
            origin,
            right,
            down,
            vp,
            eye,
            view,
        },
        items: gui::layout(m, id, [0., 0., canvas[0], canvas[1]]),
    })
}

fn billboard_layer(
    m: &DataModel,
    id: InstanceId,
    part: InstanceId,
    vp: Mat4,
    eye: Vec3,
    view: Rect,
) -> Option<(Layer, Vec3)> {
    let anchor =
        Vec3::from(gui::vector(m, part, "Position")) + Vec3::from(gui::vector(m, id, "StudsOffset"));
    let distance = anchor.distance(eye);
    if distance > gui::number(m, id, "MaxDistance", 1000.) {
        return None;
    }
    let center = project(vp, view, anchor)?;
    let side = (anchor - eye).cross(Vec3::Y).normalize_or_zero();
    let pixels_per_stud = project(vp, view, anchor + side)?.distance(center);
    let s = gui::udim2(m, id, "Size");
    let w = s[0] * pixels_per_stud + s[1];
    let h = s[2] * pixels_per_stud + s[3];
    let at = center - view.min;
    let area = [at.x - w * 0.5, at.y - h * 0.5, w, h];
    Some((
        Layer {
            map: Map::Screen(view.min.to_vec2()),
            items: gui::layout(m, id, area),
        },
        anchor,
    ))
}

fn rect_of(r: [f32; 4]) -> Rect {
    Rect::from_min_size(pos2(r[0], r[1]), vec2(r[2], r[3]))
}

fn color(rgb: [f32; 3], transparency: f32) -> Color32 {
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    Color32::from_rgba_unmultiplied(
        byte(rgb[0]),
        byte(rgb[1]),
        byte(rgb[2]),
        byte(1. - transparency),
    )
}

/// Outline of a rounded rectangle in canvas space, clockwise.
fn outline(r: Rect, corner: f32) -> Vec<Pos2> {
    let c = corner.clamp(0., r.width().min(r.height()) * 0.5);
    if c < 0.5 {
        return vec![
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ];
    }
    let mut out = Vec::with_capacity(28);
    for (center, start) in [
        (pos2(r.right() - c, r.top() + c), -0.25),
        (pos2(r.right() - c, r.bottom() - c), 0.),
        (pos2(r.left() + c, r.bottom() - c), 0.25),
        (pos2(r.left() + c, r.top() + c), 0.5),
    ] {
        for step in 0..=6 {
            let a = (start + step as f32 / 24.) * std::f32::consts::TAU;
            out.push(center + vec2(a.cos(), a.sin()) * c);
        }
    }
    out
}

fn fill(painter: &egui::Painter, map: &Map, r: Rect, item: &Item, base: [f32; 3], alpha: f32) {
    if alpha >= 1. {
        return;
    }
    let points = outline(r, item.corner);
    let Some(g) = item.gradient else {
        painter.add(egui::Shape::convex_polygon(
            points.iter().map(|&p| map.to_screen(p)).collect(),
            color(base, alpha),
            egui::Stroke::NONE,
        ));
        return;
    };
    let (sin, cos) = g.rotation.to_radians().sin_cos();
    let axis = vec2(cos, sin);
    let reach = (axis.x.abs() * r.width() + axis.y.abs() * r.height()).max(1.);
    let shade = |p: Pos2| {
        let t = ((p - r.center()).dot(axis) / reach + 0.5).clamp(0., 1.);
        let mix = std::array::from_fn(|i| base[i] * (g.from[i] + (g.to[i] - g.from[i]) * t));
        color(mix, alpha)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(map.to_screen(r.center()), shade(r.center()));
    for &p in &points {
        mesh.colored_vertex(map.to_screen(p), shade(p));
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Loads a project-relative PNG once; other ids draw a placeholder.
fn texture(
    cache: &mut std::collections::HashMap<String, Option<egui::TextureHandle>>,
    ctx: &egui::Context,
    path: &str,
) -> Option<egui::TextureId> {
    cache
        .entry(path.to_owned())
        .or_insert_with(|| {
            let file = std::path::Path::new(path);
            let local = file
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
            if !local || std::fs::metadata(file).ok()?.len() > 32 << 20 {
                return None;
            }
            let image = image::load_from_memory(&std::fs::read(file).ok()?)
                .ok()?
                .into_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            Some(ctx.load_texture(
                path,
                egui::ColorImage::from_rgba_unmultiplied(size, &image),
                egui::TextureOptions::LINEAR,
            ))
        })
        .as_ref()
        .map(|t| t.id())
}

fn text_of(m: &DataModel, id: InstanceId, key: &str) -> String {
    match m.property(id, key) {
        Some(Value::Text(s)) => s.clone(),
        _ => String::new(),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_item(
    m: &DataModel,
    painter: &egui::Painter,
    map: &Map,
    item: &Item,
    cache: &mut std::collections::HashMap<String, Option<egui::TextureHandle>>,
    hovered: bool,
    editing: bool,
) {
    let id = item.id;
    let r = rect_of(item.rect);
    let mut background = gui::vector(m, id, "BackgroundColor3");
    if hovered && gui::flag(m, id, "AutoButtonColor", false) {
        background = background.map(|v| v * 0.85);
    }
    let alpha = gui::number(m, id, "BackgroundTransparency", 0.);
    fill(painter, map, r, item, background, alpha);
    let border = gui::number(m, id, "BorderSizePixel", 0.) * item.scale;
    if border > 0. && alpha < 1. {
        let points = outline(r.expand(border * 0.5), item.corner);
        painter.add(egui::Shape::closed_line(
            points.iter().map(|&p| map.to_screen(p)).collect(),
            egui::Stroke::new(border, color(gui::vector(m, id, "BorderColor3"), alpha)),
        ));
    }
    if matches!(item.class, C::ImageLabel | C::ImageButton) {
        let path = text_of(m, id, "Image");
        let transparency = gui::number(m, id, "ImageTransparency", 0.);
        if !path.is_empty() && transparency < 1. {
            if let Some(tex) = texture(cache, painter.ctx(), &path) {
                let tint = color(gui::vector(m, id, "ImageColor3"), transparency);
                let mut mesh = egui::Mesh::with_texture(tex);
                for (p, uv) in [
                    (r.left_top(), pos2(0., 0.)),
                    (r.right_top(), pos2(1., 0.)),
                    (r.right_bottom(), pos2(1., 1.)),
                    (r.left_bottom(), pos2(0., 1.)),
                ] {
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: map.to_screen(p),
                        uv,
                        color: tint,
                    });
                }
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                painter.add(egui::Shape::mesh(mesh));
            } else {
                for line in [
                    [r.left_top(), r.right_bottom()],
                    [r.right_top(), r.left_bottom()],
                ] {
                    painter.line_segment(
                        line.map(|p| map.to_screen(p)),
                        egui::Stroke::new(1.0_f32, Color32::from_gray(120)),
                    );
                }
            }
        }
    }
    if matches!(item.class, C::TextLabel | C::TextButton | C::TextBox) && !editing {
        draw_text(m, painter, map, item);
    }
    if let Some(s) = item.stroke {
        let points = outline(r.expand(s.thickness * 0.5), item.corner + s.thickness * 0.5);
        painter.add(egui::Shape::closed_line(
            points.iter().map(|&p| map.to_screen(p)).collect(),
            egui::Stroke::new(s.thickness, color(s.color, s.transparency)),
        ));
    }
    if let Some((canvas, at)) = item.scroll {
        let t = gui::number(m, id, "ScrollBarThickness", 12.) * item.scale;
        let thumb = Color32::from_black_alpha(110);
        let mut bar = |b: Rect| {
            painter.add(egui::Shape::convex_polygon(
                outline(b, t * 0.5)
                    .iter()
                    .map(|&p| map.to_screen(p))
                    .collect(),
                thumb,
                egui::Stroke::NONE,
            ));
        };
        if t > 0. && canvas[1] > r.height() + 0.5 {
            let length = r.height() * r.height() / canvas[1];
            let y = r.top() + at[1] / canvas[1] * r.height();
            bar(Rect::from_min_size(
                pos2(r.right() - t, y),
                vec2(t, length),
            ));
        }
        if t > 0. && canvas[0] > r.width() + 0.5 {
            let length = r.width() * r.width() / canvas[0];
            let x = r.left() + at[0] / canvas[0] * r.width();
            bar(Rect::from_min_size(
                pos2(x, r.bottom() - t),
                vec2(length, t),
            ));
        }
    }
}

fn draw_text(m: &DataModel, painter: &egui::Painter, map: &Map, item: &Item) {
    let id = item.id;
    let r = rect_of(item.rect);
    let mut text = text_of(m, id, "Text");
    let mut transparency = gui::number(m, id, "TextTransparency", 0.);
    if text.is_empty() && item.class == C::TextBox {
        text = text_of(m, id, "PlaceholderText");
        transparency = transparency.max(0.45);
    }
    if text.is_empty() || transparency >= 1. {
        return;
    }
    let mut size = gui::number(m, id, "TextSize", 14.) * item.scale;
    if gui::flag(m, id, "TextScaled", false) {
        let chars = text.chars().count().max(1) as f32;
        size = (r.height() * 0.8).min(r.width() / (chars * 0.55));
    }
    // Scale glyphs with a projected face; identity for screen layers.
    let origin = map.to_screen(r.center());
    let x_axis = map.to_screen(r.center() + vec2(1., 0.)) - origin;
    let y_axis = map.to_screen(r.center() + vec2(0., 1.)) - origin;
    let zoom = y_axis.length().clamp(0.01, 20.);
    let font = (size * zoom).clamp(1., 200.);
    let wrap = if gui::flag(m, id, "TextWrapped", false) {
        r.width() * zoom
    } else {
        f32::INFINITY
    };
    let tint = color(gui::vector(m, id, "TextColor3"), transparency);
    let galley = painter.layout(text, egui::FontId::proportional(font), tint, wrap);
    let text_size = galley.size() / zoom;
    let free = r.size() - text_size;
    let place = |option: usize, free: f32| match option {
        0 => 0.,
        2 => free,
        _ => free * 0.5,
    };
    let at = r.min
        + vec2(
            place(gui::choice(m, id, "TextXAlignment", 1), free.x),
            place(gui::choice(m, id, "TextYAlignment", 1), free.y),
        );
    let mut shape = egui::epaint::TextShape::new(map.to_screen(at), galley, tint);
    shape.angle = x_axis.angle();
    painter.add(shape);
}

impl Editor {
    /// Paints every GUI layer and handles its input. Returns true when the GUI took the pointer,
    /// so the 3D scene must ignore it.
    pub(super) fn gui_overlay(&mut self, ui: &mut Ui, view: Rect, response: &egui::Response) -> bool {
        let camera = self.viewport.camera;
        let vp = camera.matrix(view.aspect_ratio());
        if let Some(state) = self.play.as_mut() {
            state.sim.set_screen([view.width(), view.height()]);
        }
        let mut world = Vec::new();
        for (id, part) in gui::world_guis(&self.model) {
            let billboard = self.model.class(id) == Some(C::BillboardGui);
            let built = if billboard {
                billboard_layer(&self.model, id, part, vp, camera.eye, view)
            } else {
                surface_layer(&self.model, id, part, vp, camera.eye, view)
                    .map(|l| (l, Vec3::from(gui::vector(&self.model, part, "Position"))))
            };
            let Some((layer, anchor)) = built else {
                continue;
            };
            if !gui::flag(&self.model, id, "AlwaysOnTop", false) {
                let to = anchor - camera.eye;
                let hit = self
                    .viewport
                    .pick(&self.model, camera.eye, to.normalize_or_zero());
                if hit.is_some_and(|(other, t)| other != part && t < to.length() - 0.05) {
                    continue;
                }
            }
            world.push((anchor.distance_squared(camera.eye), layer));
        }
        world.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut layers: Vec<Layer> = world.into_iter().map(|w| w.1).collect();
        layers.push(Layer {
            map: Map::Screen(view.min.to_vec2()),
            items: gui::screen(&self.model, [view.width(), view.height()]),
        });

        // The topmost item under the pointer across all layers.
        let pointer = response.hover_pos();
        let under = |accept: &dyn Fn(&Item) -> bool| -> Option<(Item, [f32; 2])> {
            let p = pointer?;
            layers.iter().rev().find_map(|layer| {
                let c = layer.map.from_screen(p)?;
                gui::hit(&layer.items, c, accept).map(|i| (i.clone(), c))
            })
        };
        let top = under(&|_| true);
        let button = under(&|i| matches!(i.class, C::TextButton | C::ImageButton | C::TextBox));
        let scroller = under(&|i| i.scroll.is_some());
        let opaque = under(&|i| {
            matches!(i.class, C::TextButton | C::ImageButton | C::TextBox)
                || gui::number(&self.model, i.id, "BackgroundTransparency", 0.) < 1.
        });

        let hovered = button.as_ref().map(|b| b.0.id);
        let editing = self.play.as_ref().and_then(|s| s.sim.focus());
        let base = ui.painter_at(view);
        for layer in &layers {
            for item in &layer.items {
                let clip = rect_of(item.clip);
                let screen_clip = Rect::from_points(&[
                    layer.map.to_screen(clip.left_top()),
                    layer.map.to_screen(clip.right_top()),
                    layer.map.to_screen(clip.right_bottom()),
                    layer.map.to_screen(clip.left_bottom()),
                ]);
                // Surface layers may draw strokes slightly outside; only real clipping narrows.
                let painter = if item.clip[2] <= 0. || item.clip[3] <= 0. {
                    continue;
                } else if clip.contains_rect(rect_of(item.rect)) {
                    base.clone()
                } else {
                    base.with_clip_rect(screen_clip.intersect(view))
                };
                draw_item(
                    &self.model,
                    &painter,
                    &layer.map,
                    item,
                    &mut self.viewport.images,
                    self.play.is_some() && hovered == Some(item.id),
                    editing == Some(item.id),
                );
                if self.play.is_none() && self.selection == Some(item.id) {
                    base.add(egui::Shape::closed_line(
                        outline(rect_of(item.rect), 0.)
                            .iter()
                            .map(|&p| layer.map.to_screen(p))
                            .collect(),
                        egui::Stroke::new(1.5_f32, Color32::from_rgb(0, 162, 255)),
                    ));
                }
            }
        }

        if self.play.is_none() {
            return match (response.clicked(), top) {
                (true, Some((item, _))) => {
                    self.selection = Some(item.id);
                    true
                }
                _ => false,
            };
        }

        // The focused TextBox is edited with a native egui field placed over it.
        let field = editing.and_then(|id| {
            layers.iter().find_map(|layer| {
                layer.items.iter().find(|i| i.id == id).map(|i| {
                    let r = rect_of(i.rect);
                    Rect::from_two_pos(
                        layer.map.to_screen(r.min),
                        layer.map.to_screen(r.max),
                    )
                })
            })
        });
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
        let now = top.as_ref().map(|t| (t.0.id, t.1));
        if state.hovered != now.map(|n| n.0) {
            if let Some(old) = state.hovered {
                state.sim.gui(&mut self.model, old, "MouseLeave", None);
            }
            if let Some((new, point)) = now {
                state
                    .sim
                    .gui(&mut self.model, new, "MouseEnter", Some(point));
            }
            state.hovered = now.map(|n| n.0);
        }
        if inside && pressed {
            let target = button.as_ref().map(|b| (b.0.id, b.0.class, b.1));
            state.pressed = target.map(|t| t.0);
            if let Some((id, class, point)) = target {
                if class != C::TextBox {
                    state
                        .sim
                        .gui(&mut self.model, id, "MouseButton1Down", Some(point));
                }
            }
            let boxed = target
                .filter(|t| t.1 == C::TextBox && gui::flag(&self.model, t.0, "TextEditable", true))
                .map(|t| t.0);
            if boxed != state.sim.focus() {
                if let Some(id) = boxed {
                    if gui::flag(&self.model, id, "ClearTextOnFocus", true) {
                        let _ = self
                            .model
                            .set_property(id, "Text", Value::Text(String::new()));
                    }
                }
                state.sim.set_focus(&mut self.model, boxed, false);
            }
        }
        if released {
            if let Some(id) = state.pressed.take() {
                if let Some((item, point)) = &button {
                    if item.id == id && item.class != C::TextBox {
                        for event in ["MouseButton1Up", "MouseButton1Click", "Activated"] {
                            state.sim.gui(&mut self.model, id, event, Some(*point));
                        }
                    }
                }
            }
        }
        if inside && secondary {
            if let Some((item, point)) = &button {
                state
                    .sim
                    .gui(&mut self.model, item.id, "MouseButton2Click", Some(*point));
            }
        }
        if let Some((item, _)) = &scroller {
            if inside && wheel != egui::Vec2::ZERO && gui::flag(&self.model, item.id, "ScrollingEnabled", true)
            {
                if let Some((canvas, current)) = item.scroll {
                    let direction = gui::choice(&self.model, item.id, "ScrollingDirection", 2);
                    let mut next = current;
                    if direction != 1 {
                        next[0] = (current[0] - wheel.x)
                            .clamp(0., (canvas[0] - item.rect[2]).max(0.));
                    }
                    if direction != 0 {
                        next[1] = (current[1] - wheel.y)
                            .clamp(0., (canvas[1] - item.rect[3]).max(0.));
                    }
                    let _ = self.model.set_property(
                        item.id,
                        "CanvasPosition",
                        Value::Vector3([next[0], next[1], 0.]),
                    );
                }
            }
        }
        if let (Some(id), Some(area)) = (state.sim.focus(), field) {
            let mut text = text_of(&self.model, id, "Text");
            let multiline = gui::flag(&self.model, id, "MultiLine", false);
            let edit = if multiline {
                egui::TextEdit::multiline(&mut text)
            } else {
                egui::TextEdit::singleline(&mut text)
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
        opaque.is_some()
    }
}
