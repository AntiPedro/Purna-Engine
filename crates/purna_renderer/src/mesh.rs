use glam::Vec3;
use purna_render::{wedge, Mesh};
use std::f32::consts::{PI, TAU};

pub(super) fn flat(positions: Vec<[f32; 3]>) -> Mesh {
    let normals = positions
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|v| {
            let a = Vec3::from(v[0]);
            let n = (Vec3::from(v[1]) - a)
                .cross(Vec3::from(v[2]) - a)
                .normalize_or_zero();
            [n.to_array(); 3]
        })
        .collect();
    Mesh { positions, normals }
}
pub(super) fn primitive(shape: usize) -> Mesh {
    detail(shape, 0)
}
/// Level 0 is the full mesh; each further level halves the segments of spheres and cylinders.
pub(super) fn detail(shape: usize, level: u8) -> Mesh {
    let segments = 32 >> level.min(2);
    let rings = segments / 2;
    if shape >= 3 {
        return wedge(shape == 4);
    }
    let mut positions = vec![];
    let mut triangle = |a: Vec3, b: Vec3, c: Vec3| {
        let mut t = [a, b, c];
        if (b - a).cross(c - a).dot(a) < 0. {
            t.swap(1, 2)
        }
        positions.extend(t.map(|p| (p * 0.5).to_array()));
    };
    if shape == 0 {
        for n in [Vec3::X, Vec3::Y, Vec3::Z] {
            let a = Vec3::new(n.z, n.x, n.y);
            let b = n.cross(a);
            for d in [n, -n] {
                triangle(d - a - b, d + a - b, d + a + b);
                triangle(d - a - b, d + a + b, d - a + b);
            }
        }
    } else {
        for i in 0..segments {
            let ring = |j: i32| {
                let t = TAU * j as f32 / segments as f32;
                Vec3::new(t.cos(), 0., t.sin())
            };
            let (a, b) = (ring(i), ring(i + 1));
            if shape == 2 {
                let y = Vec3::Y;
                triangle(a - y, b - y, b + y);
                triangle(a - y, b + y, a + y);
                for p in [y, -y] {
                    triangle(p, a + p, b + p);
                }
            } else {
                let point = |v: Vec3, j: i32| {
                    let t = PI * (j as f32 / rings as f32 - 0.5);
                    v * t.cos() + Vec3::Y * t.sin()
                };
                for j in 0..rings {
                    if j > 0 {
                        triangle(point(a, j), point(b, j), point(a, j + 1));
                    }
                    if j < rings - 1 {
                        triangle(point(a, j + 1), point(b, j), point(b, j + 1));
                    }
                }
            }
        }
    }
    if shape == 1 {
        let normals = positions
            .iter()
            .map(|&p| Vec3::from(p).normalize().to_array())
            .collect();
        Mesh { positions, normals }
    } else {
        flat(positions)
    }
}
#[test]
fn primitives() {
    for (shape, count) in [36, 2880, 384, 24, 18].into_iter().enumerate() {
        let m = primitive(shape);
        assert_eq!(m.positions.len(), count);
        assert_eq!(m.normals.len(), count);
        for (v, n) in m.positions.iter().zip(m.normals) {
            assert!(Vec3::from(*v).abs().max_element() <= 0.501);
            assert!((Vec3::from(n).length() - 1.).abs() < 0.001);
        }
    }
}

pub(super) static PRIMITIVES: std::sync::LazyLock<[Mesh; 5]> =
    std::sync::LazyLock::new(|| std::array::from_fn(primitive));

// Inverse-transform without normalizing: t must remain comparable between objects.
pub(super) fn hit(positions: &[[f32; 3]], model: glam::Mat4, eye: Vec3, dir: Vec3) -> Option<f32> {
    let inv = model.inverse();
    let eye = inv.transform_point3(eye).as_dvec3();
    let dir = inv.transform_vector3(dir).as_dvec3();
    let mut best = f64::INFINITY;
    for triangle in positions.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|v| Vec3::from(v).as_dvec3());
        let ab = b - a;
        let ac = c - a;
        let cross = dir.cross(ac);
        let det = ab.dot(cross);
        if det == 0. {
            continue;
        }
        let delta = eye - a;
        let u = delta.dot(cross) / det;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = delta.cross(ab);
        let v = dir.dot(q) / det;
        if v < 0. || u + v > 1. {
            continue;
        }
        let t = ac.dot(q) / det;
        if t >= 0. && t < best {
            best = t;
        }
    }
    (best <= f32::MAX as f64).then_some(best as f32)
}

#[test]
fn box_miss_does_not_hide_rear_surface() {
    let eye = Vec3::new(0.45, 0.45, -5.);
    let tree =
        super::spatial::Tree::build(&[(Vec3::ZERO, Vec3::splat(0.5)), (Vec3::Z * 3., Vec3::ONE)]);
    let result = tree.ray(eye, Vec3::Z, |i, _| {
        let model = if i == 0 {
            glam::Mat4::IDENTITY
        } else {
            glam::Mat4::from_scale_rotation_translation(
                Vec3::new(1., 1., 2.),
                glam::Quat::IDENTITY,
                Vec3::Z * 3.,
            )
        };
        hit(&PRIMITIVES[1 - i].positions, model, eye, Vec3::Z)
    });
    assert_eq!(result, Some((1, 7.)));
    assert_eq!(hit(&[[0.; 3]; 3], glam::Mat4::IDENTITY, eye, Vec3::Z), None);
}
