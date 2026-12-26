//! Part-local overlays shared by Studio and the game player.
use super::*;
pub(super) struct Projection {
    pub vp: Mat4,
    pub view: Rect,
    pub center: Vec3,
    pub q: Quat,
    pub size: Vec3,
}
impl Projection {
    fn screen(&self, v: Vec3) -> Pos2 {
        self.view.center() + vec2(v.x * self.view.width(), -v.y * self.view.height()) * 0.5
    }
    fn world(&self, v: Vec3) -> Vec3 {
        self.center + self.q * v
    }
}
pub(super) fn paint(
    m: &DataModel,
    id: InstanceId,
    class: C,
    p: Projection,
    painter: &egui::Painter,
    images: &mut Images,
) {
    let n = |key: &str| gui::number(m, id, key, 0.);
    let tint = color(gui::vector(m, id, "Color3"), n("Transparency"));
    let stroke = egui::Stroke::new(n("Thickness").clamp(0., 32.), tint);
    let line = |a, b| {
        if let Some([u, v]) = purna_renderer::clip_line(p.vp, p.world(a), p.world(b)) {
            painter.line_segment([p.screen(u), p.screen(v)], stroke);
        }
    };
    if class == C::ImageHandleAdornment {
        let Some(Value::Text(path)) = m.property(id, "Image") else {
            return;
        };
        if !path.is_empty() {
            if let Some(tex) = texture(images, painter.ctx(), path) {
                let mut mesh = egui::Mesh::with_texture(tex);
                for uv in [pos2(0., 0.), pos2(1., 0.), pos2(1., 1.), pos2(0., 1.)] {
                    let v = p.vp
                        * p.world(Vec3::new(
                            (uv.x - 0.5) * n("Width"),
                            (0.5 - uv.y) * n("Height"),
                            0.,
                        ))
                        .extend(1.);
                    if v.w <= 0.01 || v.z <= 0. || v.z >= v.w {
                        return;
                    }
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: p.screen(v.truncate() / v.w),
                        uv,
                        color: tint,
                    });
                }
                mesh.indices.extend([0, 1, 2, 0, 2, 3]);
                painter.add(egui::Shape::mesh(mesh));
            }
        }
    }
    geometry(
        class,
        p.size,
        Vec3::from(gui::vector(m, id, "Size")),
        gui::choice(m, id, "TargetSurface", 1),
        n,
        line,
    );
}
fn geometry(
    class: C,
    parent: Vec3,
    custom: Vec3,
    face: usize,
    n: impl Fn(&str) -> f32,
    mut line: impl FnMut(Vec3, Vec3),
) {
    let radius = n("Radius").abs();
    let angle =
        |i: usize, count: usize| (std::f32::consts::TAU * i as f32 / count as f32).sin_cos();
    match class {
        C::SelectionBox | C::BoxHandleAdornment | C::SurfaceSelection | C::ImageHandleAdornment => {
            let size = match class {
                C::BoxHandleAdornment => custom,
                C::ImageHandleAdornment => Vec3::new(n("Width"), n("Height"), 0.),
                _ => parent,
            } * 0.5;
            let corner = |bits: usize| {
                Vec3::new(
                    if bits & 1 == 0 { -1. } else { 1. },
                    if bits & 2 == 0 { -1. } else { 1. },
                    if bits & 4 == 0 { -1. } else { 1. },
                ) * size
            };
            let side = match class {
                C::SurfaceSelection => Some(face),
                C::ImageHandleAdornment => Some(2),
                _ => None,
            };
            for bits in 0..8 {
                for axis in 0..3 {
                    let mask = 1 << axis;
                    if bits & mask != 0
                        || side.is_some_and(|f| {
                            axis == f % 3 || ((bits & (1 << (f % 3))) == 0) != (f >= 3)
                        })
                    {
                        continue;
                    }
                    line(corner(bits), corner(bits | mask));
                }
            }
        }
        C::SelectionSphere | C::SphereHandleAdornment => {
            let r = if class == C::SelectionSphere {
                parent.length() * 0.5
            } else {
                radius
            };
            for axis in 0..3 {
                let point = |i| {
                    let (s, c) = angle(i, 48);
                    let mut v = Vec3::ZERO;
                    v[(axis + 1) % 3] = r * s;
                    v[(axis + 2) % 3] = r * c;
                    v
                };
                for i in 0..48 {
                    line(point(i), point(i + 1));
                }
            }
        }
        C::CylinderHandleAdornment | C::ConeHandleAdornment | C::PyramidHandleAdornment => {
            let h = Vec3::Y * n("Height") * 0.5;
            let pyramid = class == C::PyramidHandleAdornment;
            let count = if pyramid {
                n("Sides").round().clamp(3., 64.) as usize
            } else {
                32
            };
            let point = |i| {
                let (s, c) = angle(i, count);
                Vec3::new(s, 0., c) * radius
            };
            for i in 0..count {
                let a = point(i);
                let b = point(i + 1);
                line(a - h, b - h);
                let cylinder = class == C::CylinderHandleAdornment;
                if cylinder {
                    line(a + h, b + h);
                }
                if pyramid || i % 4 == 0 {
                    line(a - h, if cylinder { a + h } else { h });
                }
            }
        }
        C::LineHandleAdornment => line(Vec3::ZERO, -Vec3::Z * n("Length")),
        C::ParabolaAdornment => {
            let (a, b, c, range) = (n("A"), n("B"), n("C"), n("Range"));
            let point = |i: i32| {
                let x = range * i as f32 / 48.;
                Vec3::new(x, (a * x + b) * x + c, 0.)
            };
            for i in 0..48 {
                line(point(i), point(i + 1));
            }
        }
        _ => {}
    }
}
#[test]
fn distinct_wire_shapes_have_expected_edges() {
    for (class, count) in [
        (C::SelectionBox, 12),
        (C::SelectionSphere, 144),
        (C::SurfaceSelection, 4),
        (C::BoxHandleAdornment, 12),
        (C::SphereHandleAdornment, 144),
        (C::CylinderHandleAdornment, 72),
        (C::ConeHandleAdornment, 40),
        (C::PyramidHandleAdornment, 8),
        (C::LineHandleAdornment, 1),
        (C::ImageHandleAdornment, 4),
        (C::ParabolaAdornment, 48),
    ] {
        let mut edges = 0;
        geometry(
            class,
            Vec3::ONE,
            Vec3::ONE,
            1,
            |_| 4.,
            |a, b| {
                assert!(a.is_finite() && b.is_finite() && a != b);
                edges += 1;
            },
        );
        assert_eq!(edges, count, "{class:?}");
    }
}
