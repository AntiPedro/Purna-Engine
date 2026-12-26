//! Geometry behind the Studio UI designer. Rectangles are `[x, y, width, height]` in canvas
//! pixels; `UDim2` values are `[scale_x, offset_x, scale_y, offset_y]`.

/// Resize by dragging the handle at `handle` (-1, 0 or 1 per axis) by `delta` offset pixels.
/// The opposite edge stays put for any anchor point, and no side drops below one pixel.
pub fn resize(
    position: [f32; 4],
    size: [f32; 4],
    anchor: [f32; 2],
    handle: [i8; 2],
    delta: [f32; 2],
    pixels: [f32; 2],
) -> ([f32; 4], [f32; 4]) {
    let (mut p, mut s) = (position, size);
    for axis in 0..2 {
        let side = f32::from(handle[axis]);
        if side == 0. {
            continue;
        }
        let grow = (delta[axis] * side).max(1. - pixels[axis]);
        let offset = axis * 2 + 1;
        s[offset] += grow;
        p[offset] += if side > 0. {
            grow * anchor[axis]
        } else {
            -grow * (1. - anchor[axis])
        };
    }
    (p, s)
}

/// Smallest rectangle around all of `rects`.
pub fn bounds(rects: impl IntoIterator<Item = [f32; 4]>) -> Option<[f32; 4]> {
    let mut rects = rects.into_iter();
    let first = rects.next()?;
    let (mut lo, mut hi) = (
        [first[0], first[1]],
        [first[0] + first[2], first[1] + first[3]],
    );
    for r in rects {
        for axis in 0..2 {
            lo[axis] = lo[axis].min(r[axis]);
            hi[axis] = hi[axis].max(r[axis] + r[axis + 2]);
        }
    }
    Some([lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1]])
}

/// Where `rect` lands when its group's bounds change from `from` to `to`: positions and
/// sizes stretch in proportion.
pub fn scale_in(rect: [f32; 4], from: [f32; 4], to: [f32; 4]) -> [f32; 4] {
    let mut out = rect;
    for axis in 0..2 {
        let ratio = to[axis + 2] / from[axis + 2].max(1e-3);
        out[axis] = to[axis] + (rect[axis] - from[axis]) * ratio;
        out[axis + 2] = (rect[axis + 2] * ratio).max(1.);
    }
    out
}

/// Moves and sizes `position` and `size` offsets so a canvas rectangle goes from `old` to
/// `new` for any anchor point. `scale` is the product of the enclosing `UIScale`s.
pub fn refit(
    position: [f32; 4],
    size: [f32; 4],
    anchor: [f32; 2],
    old: [f32; 4],
    new: [f32; 4],
    scale: f32,
) -> ([f32; 4], [f32; 4]) {
    let (mut p, mut s) = (position, size);
    for axis in 0..2 {
        let grow = new[axis + 2] - old[axis + 2];
        let offset = axis * 2 + 1;
        s[offset] += grow / scale;
        p[offset] += (new[axis] - old[axis] + anchor[axis] * grow) / scale;
    }
    (p, s)
}

/// Correction that puts the nearest of `rect`'s edges or centre onto a target line along
/// `axis`, with the matched line, if one is within `threshold`.
pub fn snap(
    rect: [f32; 4],
    targets: &[[f32; 4]],
    axis: usize,
    threshold: f32,
) -> Option<(f32, f32)> {
    let lines = |r: [f32; 4]| [r[axis], r[axis] + r[axis + 2] * 0.5, r[axis] + r[axis + 2]];
    let mut best: Option<(f32, f32)> = None;
    for target in targets {
        for line in lines(*target) {
            for own in lines(rect) {
                let shift = line - own;
                if shift.abs() <= threshold && best.is_none_or(|b| shift.abs() < b.0.abs()) {
                    best = Some((shift, line));
                }
            }
        }
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    CenterX,
    Right,
    Top,
    CenterY,
    Bottom,
}
/// Movement that aligns `rect` inside `bounds`.
pub fn align(rect: [f32; 4], bounds: [f32; 4], how: Align) -> [f32; 2] {
    let (axis, at) = match how {
        Align::Left => (0, 0.),
        Align::CenterX => (0, 0.5),
        Align::Right => (0, 1.),
        Align::Top => (1, 0.),
        Align::CenterY => (1, 0.5),
        Align::Bottom => (1, 1.),
    };
    let mut delta = [0.; 2];
    delta[axis] = bounds[axis] + (bounds[axis + 2] - rect[axis + 2]) * at - rect[axis];
    delta
}

/// New `Position` that leaves the object where it is after its `AnchorPoint` changes.
pub fn reanchor(position: [f32; 4], old: [f32; 2], new: [f32; 2], size: [f32; 2]) -> [f32; 4] {
    let mut p = position;
    p[1] += (new[0] - old[0]) * size[0];
    p[3] += (new[1] - old[1]) * size[1];
    p
}

/// Fold pixel offsets into scale so the object follows the parent's size.
pub fn to_scale(u: [f32; 4], parent: [f32; 2]) -> [f32; 4] {
    let [w, h] = parent.map(|v| v.max(1.));
    [u[0] + u[1] / w, 0., u[2] + u[3] / h, 0.]
}
/// Fold scale into pixel offsets so the object keeps a fixed size.
pub fn to_offset(u: [f32; 4], parent: [f32; 2]) -> [f32; 4] {
    [
        0.,
        (u[0] * parent[0] + u[1]).round(),
        0.,
        (u[2] * parent[1] + u[3]).round(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Left and right edge of an object in a 1000 px wide parent.
    fn edges(p: [f32; 4], s: [f32; 4], anchor: f32) -> (f32, f32) {
        let width = s[0] * 1000. + s[1];
        let left = p[0] * 1000. + p[1] - anchor * width;
        (left, left + width)
    }
    #[test]
    fn resizing_keeps_the_opposite_edge_for_any_anchor() {
        for anchor in [0., 0.5, 1.] {
            let (p, s) = ([0.5, 0., 0., 0.], [0., 200., 0., 100.]);
            let before = edges(p, s, anchor);
            let a = [anchor, 0.];
            let (p1, s1) = resize(p, s, a, [1, 0], [30., 0.], [200., 100.]);
            assert_eq!(edges(p1, s1, anchor), (before.0, before.1 + 30.));
            let (p2, s2) = resize(p, s, a, [-1, 0], [30., 0.], [200., 100.]);
            assert_eq!(edges(p2, s2, anchor), (before.0 + 30., before.1));
        }
    }
    #[test]
    fn snap_align_anchor_and_units() {
        let parent = [0., 0., 800., 600.];
        assert_eq!(
            snap([297., 10., 200., 50.], &[parent], 0, 6.),
            Some((3., 400.))
        );
        assert_eq!(snap([150., 10., 20., 20.], &[parent], 0, 6.), None);
        assert_eq!(
            align([10., 10., 100., 40.], parent, Align::Right),
            [690., 0.]
        );
        assert_eq!(
            align([10., 10., 100., 40.], parent, Align::CenterY),
            [0., 270.]
        );
        let p = reanchor([0., 10., 0., 20.], [0., 0.], [0.5, 1.], [100., 40.]);
        assert_eq!(p, [0., 60., 0., 60.]);
        let scaled = to_scale([0.25, 100., 0., 60.], [800., 600.]);
        assert_eq!(scaled, [0.375, 0., 0.1, 0.]);
        assert_eq!(to_offset(scaled, [800., 600.]), [0., 300., 0., 60.]);
    }
}

#[test]
fn group_resize_keeps_proportions_and_anchors() {
    let a = [10., 10., 20., 20.];
    let b = [50., 30., 40., 10.];
    let old = bounds([a, b]).unwrap();
    assert_eq!(old, [10., 10., 80., 30.]);
    let new = [10., 10., 160., 60.];
    assert_eq!(scale_in(a, old, new), [10., 10., 40., 40.]);
    assert_eq!(scale_in(b, old, new), [90., 50., 80., 20.]);
    let zero = [0.; 4];
    let (p, s) = refit(zero, zero, [0.5, 1.], b, scale_in(b, old, new), 2.);
    assert_eq!(s, [0., 20., 0., 5.]);
    assert_eq!(p, [0., 30., 0., 15.]);
}
