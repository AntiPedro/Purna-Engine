//! Screen-size level of detail for the built-in spheres and cylinders.
/// Pixels of projected radius below which a part is not drawn at all.
pub(super) const INVISIBLE: f32 = 0.35;

/// Radius on screen, in pixels, of a ball `radius` wide at `distance` from the eye.
pub(super) fn pixels(radius: f32, distance: f32, fov: f32, height: u32) -> f32 {
    radius / distance.max(radius).max(1e-3) * height as f32 * 0.5 / (fov * 0.5).tan()
}

/// 0 is the full mesh. Only spheres (1) and cylinders (2) have coarser ones.
pub(super) fn level(shape: usize, pixels: f32) -> u8 {
    match (shape, pixels) {
        (1 | 2, p) if p < 10. => 2,
        (1 | 2, p) if p < 40. => 1,
        _ => 0,
    }
}

#[test]
fn coarser_meshes_for_smaller_parts() {
    use super::mesh;
    let near = pixels(1., 5., 1.05, 720);
    let mid = pixels(1., 30., 1.05, 720);
    let far = pixels(1., 200., 1.05, 720);
    assert_eq!(
        [near, mid, far].map(|p| level(1, p)),
        [0, 1, 2],
        "{near} {mid} {far}"
    );
    assert_eq!(level(0, far), 0);
    for shape in [1, 2] {
        let counts = [0, 1, 2].map(|l| mesh::detail(shape, l).positions.len());
        assert!(counts[0] > counts[1] && counts[1] > counts[2], "{counts:?}");
    }
}

/// Dense static mesh levels keep the cell width near one to two screen pixels.
/// Preserve existing small-mesh thresholds, including the two legacy levels.
pub(super) fn mesh_level(triangles: usize, radius: f32) -> u8 {
    if radius < 12. {
        2
    } else if radius < 40. {
        1
    } else if triangles >= 80_000 && radius < 80. {
        3
    } else if triangles >= 160_000 && radius < 160. {
        4
    } else if triangles >= 500_000 && radius < 320. {
        5
    } else {
        0
    }
}
pub(super) fn mesh_cells(level: u8) -> f32 {
    match level {
        1 => 32.,
        2 => 12.,
        3 => 80.,
        4 => 160.,
        5 => 320.,
        _ => unreachable!(),
    }
}
/// A fully contained box needs no per-triangle remap. Its original index
/// range can be instanced and reused by every shadow pass.
pub(super) fn inside_view(m: glam::Mat4, half: glam::Vec3) -> bool {
    let [x, y, z, w] = [0, 1, 2, 3].map(|i| m.row(i));
    [w + x, w - x, w + y, w - y, z, w - z]
        .iter()
        .all(|p| p.w >= p.truncate().abs().dot(half))
}
#[test]
fn dense_screen_budget_and_frustum_edges() {
    assert_eq!(
        [60., 120., 240., 500.].map(|p| mesh_level(850_286, p)),
        [3, 4, 5, 0]
    );
    assert_eq!(mesh_level(30_000, 120.), 0);
    let m = glam::Mat4::from_translation(glam::Vec3::Z * 0.5);
    assert!(inside_view(m, glam::Vec3::splat(0.2)));
    assert!(!inside_view(m, glam::Vec3::splat(1.2)));
}
