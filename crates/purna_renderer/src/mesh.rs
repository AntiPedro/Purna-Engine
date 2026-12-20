use glam::Vec3;
use purna_render::{wedge, Mesh};
use std::f32::consts::{PI, TAU};

pub(super) fn flat(positions: Vec<[f32; 3]>) -> Mesh {
    let normals = positions
        .chunks_exact(3)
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
        for i in 0..32 {
            let ring = |j: i32| {
                let t = TAU * j as f32 / 32.;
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
                    let t = PI * (j as f32 / 16. - 0.5);
                    v * t.cos() + Vec3::Y * t.sin()
                };
                for j in 0..16 {
                    if j > 0 {
                        triangle(point(a, j), point(b, j), point(a, j + 1));
                    }
                    if j < 15 {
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
