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
