//! GUI layout: turns the GUI subtree of a model into screen rectangles in paint order.
//!
//! Pure data, so hosts (the editor, tests, C++ `AbsoluteSize`) agree on one result.
//! Rectangles are `[x, y, width, height]` in pixels with the origin at the top left.
use crate::{ClassName as C, DataModel, InstanceId, Value};

pub type Rect = [f32; 4];

/// `UIStroke` of an element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub color: [f32; 3],
    pub thickness: f32,
    pub transparency: f32,
}

/// `UIGradient` of an element: two colors along `rotation` degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gradient {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub rotation: f32,
}

/// One visible GUI object.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: InstanceId,
    pub class: C,
    pub rect: Rect,
    /// Reference for UDim2, including canvas scrolling and the parent's padding.
    pub parent_area: Rect,
    /// Visible region after every clipping ancestor.
    pub clip: Rect,
    /// Product of all `UIScale` factors; offsets and text sizes are multiplied by it.
    pub scale: f32,
    /// Corner radius in pixels.
    pub corner: f32,
    pub stroke: Option<Stroke>,
    pub gradient: Option<Gradient>,
    /// Canvas size and clamped canvas position of a `ScrollingFrame`.
    pub scroll: Option<([f32; 2], [f32; 2])>,
}

pub fn number(m: &DataModel, id: InstanceId, key: &str, default: f32) -> f32 {
    match m.property(id, key) {
        Some(Value::Number(n)) => *n as f32,
        _ => default,
    }
}

pub fn flag(m: &DataModel, id: InstanceId, key: &str, default: bool) -> bool {
    match m.property(id, key) {
        Some(Value::Bool(b)) => *b,
        _ => default,
    }
}

pub fn choice(m: &DataModel, id: InstanceId, key: &str, default: usize) -> usize {
    match m.property(id, key) {
        Some(Value::Enum(i)) => *i,
        _ => default,
    }
}

pub fn vector(m: &DataModel, id: InstanceId, key: &str) -> [f32; 3] {
    match m.property(id, key) {
        Some(Value::Vector3(v) | Value::Color3(v)) => *v,
        _ => [0.; 3],
    }
}

/// `[scale x, offset x, scale y, offset y]`; a `UDim` uses the first two.
pub fn udim2(m: &DataModel, id: InstanceId, key: &str) -> [f32; 4] {
    match m.property(id, key) {
        Some(Value::UDim2(v)) => *v,
        _ => [0.; 4],
    }
}

fn modifier(m: &DataModel, id: InstanceId, class: C) -> Option<InstanceId> {
    m.children(id)
        .iter()
        .copied()
        .find(|&c| m.class(c) == Some(class))
}

fn intersect(a: Rect, b: Rect) -> Rect {
    let x = a[0].max(b[0]);
    let y = a[1].max(b[1]);
    let r = (a[0] + a[2]).min(b[0] + b[2]);
    let bottom = (a[1] + a[3]).min(b[1] + b[3]);
    [x, y, (r - x).max(0.), (bottom - y).max(0.)]
}

pub fn contains(r: Rect, p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
}

/// Visible GUI objects directly under `parent`; folders are transparent, as in Roblox.
fn gui_children(m: &DataModel, parent: InstanceId, out: &mut Vec<InstanceId>, depth: usize) {
    for &c in m.children(parent) {
        match m.class(c) {
            Some(C::Folder) if depth < 32 => gui_children(m, c, out, depth + 1),
            Some(class) if class.is_gui_object() && flag(m, c, "Visible", true) => out.push(c),
            _ => {}
        }
    }
}

struct Placed {
    id: InstanceId,
    rect: Rect,
    scale: f32,
}

/// Size of one object inside `area`, after `UIAspectRatioConstraint` and its own `UIScale`.
fn size_of(m: &DataModel, id: InstanceId, area: Rect, scale: f32) -> ([f32; 2], f32) {
    let s = udim2(m, id, "Size");
    constrained_size(
        m,
        id,
        [s[0] * area[2] + s[1] * scale, s[2] * area[3] + s[3] * scale],
        scale,
    )
}
/// Font limits in layout pixels. A conflicting minimum takes precedence.
pub fn text_limits(m: &DataModel, id: InstanceId, scale: f32) -> [f32; 2] {
    let Some(c) = modifier(m, id, C::UITextSizeConstraint) else {
        return [0., f32::MAX];
    };
    let min = number(m, c, "MinTextSize", 1.).clamp(1., 200.);
    let max = number(m, c, "MaxTextSize", 100.).clamp(min, 200.);
    [min * scale, max * scale]
}
fn constrained_size(m: &DataModel, id: InstanceId, size: [f32; 2], scale: f32) -> ([f32; 2], f32) {
    let [mut w, mut h] = size.map(|v| v.max(0.));
    if let Some(a) = modifier(m, id, C::UIAspectRatioConstraint) {
        let ratio = number(m, a, "AspectRatio", 1.).max(0.001);
        let width_dominant = choice(m, a, "DominantAxis", 0) == 0;
        if choice(m, a, "AspectType", 0) == 1 {
            // ScaleWithParentSize: the dominant axis keeps its size.
            if width_dominant {
                h = w / ratio;
            } else {
                w = h * ratio;
            }
        } else if h > 0. && w / h > ratio {
            w = h * ratio;
        } else {
            h = w / ratio;
        }
    }
    if let Some(c) = modifier(m, id, C::UISizeConstraint) {
        let lo = vector(m, c, "MinSize").map(|v| v.max(0.) * scale);
        let hi = vector(m, c, "MaxSize").map(|v| v.max(0.) * scale);
        w = w.clamp(lo[0], hi[0].max(lo[0]));
        h = h.clamp(lo[1], hi[1].max(lo[1]));
    }
    let own = modifier(m, id, C::UIScale).map_or(1., |u| number(m, u, "Scale", 1.).max(0.));
    ([w * own, h * own], scale * own)
}

fn align(option: usize, free: f32) -> f32 {
    match option {
        1 => free * 0.5,
        2 => free,
        _ => 0.,
    }
}

fn sort_for_layout(m: &DataModel, layout: InstanceId, ids: &mut [InstanceId]) {
    match choice(m, layout, "SortOrder", 2) {
        0 => ids.sort_by(|&a, &b| m.name(a).cmp(&m.name(b))),
        _ => ids.sort_by(|&a, &b| {
            number(m, a, "LayoutOrder", 0.).total_cmp(&number(m, b, "LayoutOrder", 0.))
        }),
    }
}

fn content_area(m: &DataModel, parent: InstanceId, outer: Rect, scale: f32) -> Rect {
    let mut area = outer;
    if let Some(p) = modifier(m, parent, C::UIPadding) {
        let pad = |key: &str, full: f32| {
            let u = udim2(m, p, key);
            u[0] * full + u[1] * scale
        };
        let (l, r) = (pad("PaddingLeft", outer[2]), pad("PaddingRight", outer[2]));
        let (t, b) = (pad("PaddingTop", outer[3]), pad("PaddingBottom", outer[3]));
        area = [
            outer[0] + l,
            outer[1] + t,
            (outer[2] - l - r).max(0.),
            (outer[3] - t - b).max(0.),
        ];
    }
    area
}

/// Rectangles of the direct GUI children inside the padded content area.
fn arrange(m: &DataModel, parent: InstanceId, area: Rect, scale: f32) -> Vec<Placed> {
    let mut ids = Vec::new();
    gui_children(m, parent, &mut ids, 0);
    if let Some(list) = modifier(m, parent, C::UIListLayout) {
        sort_for_layout(m, list, &mut ids);
        let vertical = choice(m, list, "FillDirection", 1) == 1;
        let gap = udim2(m, list, "Padding");
        let gap = if vertical {
            gap[0] * area[3] + gap[1] * scale
        } else {
            gap[0] * area[2] + gap[1] * scale
        };
        let horizontal = choice(m, list, "HorizontalAlignment", 0);
        let upright = choice(m, list, "VerticalAlignment", 0);
        let sizes: Vec<_> = ids.iter().map(|&id| size_of(m, id, area, scale)).collect();
        let axis = usize::from(vertical);
        let total: f32 = sizes.iter().map(|s| s.0[axis]).sum::<f32>()
            + gap * sizes.len().saturating_sub(1) as f32;
        let mut cursor = if vertical {
            area[1] + align(upright, area[3] - total)
        } else {
            area[0] + align(horizontal, area[2] - total)
        };
        return ids
            .into_iter()
            .zip(sizes)
            .map(|(id, ([w, h], scale))| {
                let (x, y) = if vertical {
                    (area[0] + align(horizontal, area[2] - w), cursor)
                } else {
                    (cursor, area[1] + align(upright, area[3] - h))
                };
                cursor += if vertical { h } else { w } + gap;
                Placed {
                    id,
                    rect: [x, y, w, h],
                    scale,
                }
            })
            .collect();
    }
    if let Some(grid) = modifier(m, parent, C::UIGridLayout) {
        sort_for_layout(m, grid, &mut ids);
        let cell = udim2(m, grid, "CellSize");
        let pad = udim2(m, grid, "CellPadding");
        let cw = (cell[0] * area[2] + cell[1] * scale).max(1.);
        let ch = (cell[2] * area[3] + cell[3] * scale).max(1.);
        let px = pad[0] * area[2] + pad[1] * scale;
        let py = pad[2] * area[3] + pad[3] * scale;
        let horizontal = choice(m, grid, "FillDirection", 0) == 0;
        let (length, step) = if horizontal {
            (area[2] + px, (cw + px).max(1.))
        } else {
            (area[3] + py, (ch + py).max(1.))
        };
        let mut per_line = (length / step).floor().max(1.) as usize;
        let max = number(m, grid, "FillDirectionMaxCells", 0.) as usize;
        if max > 0 {
            per_line = per_line.min(max);
        }
        let used = per_line.min(ids.len());
        let lines = ids.len().div_ceil(per_line);
        let (columns, rows) = if horizontal {
            (used, lines)
        } else {
            (lines, used)
        };
        let block_w = columns as f32 * (cw + px) - px;
        let block_h = rows as f32 * (ch + py) - py;
        let x0 = area[0] + align(choice(m, grid, "HorizontalAlignment", 0), area[2] - block_w);
        let y0 = area[1] + align(choice(m, grid, "VerticalAlignment", 0), area[3] - block_h);
        return ids
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                let (col, row) = if horizontal {
                    (i % per_line, i / per_line)
                } else {
                    (i / per_line, i % per_line)
                };
                let ([width, height], scale) = constrained_size(m, id, [cw, ch], scale);
                Placed {
                    id,
                    rect: [
                        x0 + col as f32 * (cw + px),
                        y0 + row as f32 * (ch + py),
                        width,
                        height,
                    ],
                    scale,
                }
            })
            .collect();
    }
    ids.into_iter()
        .map(|id| {
            let ([w, h], child_scale) = size_of(m, id, area, scale);
            let p = udim2(m, id, "Position");
            let a = vector(m, id, "AnchorPoint");
            Placed {
                id,
                rect: [
                    area[0] + p[0] * area[2] + p[1] * scale - a[0] * w,
                    area[1] + p[2] * area[3] + p[3] * scale - a[1] * h,
                    w,
                    h,
                ],
                scale: child_scale,
            }
        })
        .collect()
}

fn walk(
    m: &DataModel,
    parent: InstanceId,
    area: Rect,
    clip: Rect,
    scale: f32,
    depth: usize,
    out: &mut Vec<Item>,
) {
    if depth > 64 {
        return;
    }
    let area = content_area(m, parent, area, scale);
    let mut kids = arrange(m, parent, area, scale);
    // Sibling ZIndex behaviour: a stable sort, then depth first.
    kids.sort_by(|a, b| number(m, a.id, "ZIndex", 1.).total_cmp(&number(m, b.id, "ZIndex", 1.)));
    for Placed { id, rect, scale } in kids {
        let Some(class) = m.class(id) else {
            continue;
        };
        let corner = modifier(m, id, C::UICorner).map_or(0., |c| {
            let r = udim2(m, c, "CornerRadius");
            (r[0] * rect[2].min(rect[3]) + r[1] * scale).clamp(0., rect[2].min(rect[3]) * 0.5)
        });
        let stroke = modifier(m, id, C::UIStroke)
            .filter(|&s| flag(m, s, "Enabled", true))
            .map(|s| Stroke {
                color: vector(m, s, "Color"),
                thickness: number(m, s, "Thickness", 1.) * scale,
                transparency: number(m, s, "Transparency", 0.),
            });
        let gradient = modifier(m, id, C::UIGradient)
            .filter(|&g| flag(m, g, "Enabled", true))
            .map(|g| Gradient {
                from: vector(m, g, "Color0"),
                to: vector(m, g, "Color1"),
                rotation: number(m, g, "Rotation", 0.),
            });
        let at = out.len();
        out.push(Item {
            id,
            class,
            rect,
            parent_area: area,
            clip,
            scale,
            corner,
            stroke,
            gradient,
            scroll: None,
        });
        if class == C::ScrollingFrame {
            let inner_clip = intersect(clip, rect);
            let size = udim2(m, id, "CanvasSize");
            let mut canvas = [
                (size[0] * rect[2] + size[1] * scale).max(rect[2]),
                (size[2] * rect[3] + size[3] * scale).max(rect[3]),
            ];
            let auto = choice(m, id, "AutomaticCanvasSize", 0);
            if auto != 0 {
                let probe = [rect[0], rect[1], canvas[0], canvas[1]];
                for k in arrange(m, id, content_area(m, id, probe, scale), scale) {
                    if auto == 1 || auto == 3 {
                        canvas[0] = canvas[0].max(k.rect[0] + k.rect[2] - rect[0]);
                    }
                    if auto == 2 || auto == 3 {
                        canvas[1] = canvas[1].max(k.rect[1] + k.rect[3] - rect[1]);
                    }
                }
            }
            let wanted = vector(m, id, "CanvasPosition");
            let pos = [
                wanted[0].clamp(0., (canvas[0] - rect[2]).max(0.)),
                wanted[1].clamp(0., (canvas[1] - rect[3]).max(0.)),
            ];
            out[at].scroll = Some((canvas, pos));
            let inner = [rect[0] - pos[0], rect[1] - pos[1], canvas[0], canvas[1]];
            walk(m, id, inner, inner_clip, scale, depth + 1, out);
        } else {
            let inner_clip = if flag(m, id, "ClipsDescendants", false) {
                intersect(clip, rect)
            } else {
                clip
            };
            walk(m, id, rect, inner_clip, scale, depth + 1, out);
        }
    }
}

/// Lays out the contents of one GUI container (`ScreenGui`, `BillboardGui`, `SurfaceGui`).
pub fn layout(m: &DataModel, root: InstanceId, area: Rect) -> Vec<Item> {
    let mut out = Vec::new();
    let scale = modifier(m, root, C::UIScale).map_or(1., |u| number(m, u, "Scale", 1.).max(0.));
    walk(m, root, area, area, scale, 0, &mut out);
    out
}

/// Every enabled `ScreenGui` in `StarterGui`, ordered by `DisplayOrder`.
pub fn screen_guis(m: &DataModel) -> Vec<InstanceId> {
    let mut stack = m.children(m.service(C::StarterGui)).to_vec();
    stack.reverse();
    let mut guis = Vec::new();
    while let Some(id) = stack.pop() {
        match m.class(id) {
            Some(C::ScreenGui) if flag(m, id, "Enabled", true) => guis.push(id),
            Some(C::Folder) => stack.extend(m.children(id).iter().rev()),
            _ => {}
        }
    }
    guis.sort_by(|&a, &b| {
        number(m, a, "DisplayOrder", 0.).total_cmp(&number(m, b, "DisplayOrder", 0.))
    });
    guis
}

/// All screen GUI objects for a viewport of `size` pixels.
pub fn screen(m: &DataModel, size: [f32; 2]) -> Vec<Item> {
    screen_guis(m)
        .into_iter()
        .flat_map(|g| layout(m, g, [0., 0., size[0], size[1]]))
        .collect()
}

/// Enabled `BillboardGui`/`SurfaceGui` objects with the part each one is attached to.
pub fn world_guis(m: &DataModel) -> Vec<(InstanceId, InstanceId)> {
    let mut stack = vec![m.service(C::Workspace), m.service(C::StarterGui)];
    let mut out = Vec::new();
    while let Some(id) = stack.pop() {
        stack.extend_from_slice(m.children(id));
        if !matches!(m.class(id), Some(C::BillboardGui | C::SurfaceGui))
            || !flag(m, id, "Enabled", true)
        {
            continue;
        }
        let adornee = match m.property(id, "Adornee") {
            Some(Value::Text(path)) if !path.is_empty() => m.resolve_path(path),
            _ => m.parent(id),
        };
        if let Some(part) = adornee.filter(|&p| m.class(p).is_some_and(C::is_base_part)) {
            out.push((id, part));
        }
    }
    out
}

/// Topmost item under `point` accepted by `filter`.
pub fn hit(items: &[Item], point: [f32; 2], filter: impl Fn(&Item) -> bool) -> Option<&Item> {
    items
        .iter()
        .rev()
        .find(|i| contains(i.rect, point) && contains(i.clip, point) && filter(i))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(m: &mut DataModel, id: InstanceId, key: &str, value: Value) {
        m.set_property(id, key, value).unwrap();
    }

    fn screen_gui(m: &mut DataModel) -> InstanceId {
        m.create(C::ScreenGui, m.service(C::StarterGui)).unwrap()
    }

    #[test]
    fn responsive_constraints_survive_save_and_drive_anchors_and_grid() {
        let mut m = DataModel::new();
        let root = screen_gui(&mut m);
        let label = m.create(C::TextLabel, root).unwrap();
        set(&mut m, label, "Size", Value::UDim2([0.5, 0., 0., 40.]));
        set(&mut m, label, "Position", Value::UDim2([0.5, 0., 0., 0.]));
        set(&mut m, label, "AnchorPoint", Value::Vector3([0.5, 0., 0.]));
        let c = m.create(C::UISizeConstraint, label).unwrap();
        set(&mut m, c, "MinSize", Value::Vector3([120., 30., 0.]));
        set(&mut m, c, "MaxSize", Value::Vector3([300., 80., 0.]));
        let t = m.create(C::UITextSizeConstraint, label).unwrap();
        set(&mut m, t, "MinTextSize", Value::Number(12.));
        set(&mut m, t, "MaxTextSize", Value::Number(24.));
        let mut m = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
        let item = &screen(&m, [1000., 600.])[0];
        assert_eq!(item.rect, [350., 0., 300., 40.]);
        assert_eq!(screen(&m, [200., 600.])[0].rect, [40., 0., 120., 40.]);
        assert_eq!(text_limits(&m, item.id, 1.5), [18., 36.]);
        let root = m.parent(item.id).unwrap();
        m.create(C::UIGridLayout, root).unwrap();
        assert_eq!(screen(&m, [800., 600.])[0].rect, [0., 0., 120., 80.]);
        assert!(m.create(C::UITextSizeConstraint, root).is_err());
    }

    #[test]
    fn position_size_and_anchor_follow_udim2() {
        let mut m = DataModel::new();
        let gui = screen_gui(&mut m);
        let f = m.create(C::Frame, gui).unwrap();
        set(&mut m, f, "Position", Value::UDim2([0.5, 0., 0.5, 10.]));
        set(&mut m, f, "Size", Value::UDim2([0., 100., 0.5, 0.]));
        set(&mut m, f, "AnchorPoint", Value::Vector3([0.5, 0.5, 0.]));
        let items = screen(&m, [800., 600.]);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].rect, [350., 160., 100., 300.]);
        set(&mut m, f, "Visible", Value::Bool(false));
        assert!(screen(&m, [800., 600.]).is_empty());
    }

    #[test]
    fn list_and_padding_stack_by_layout_order() {
        let mut m = DataModel::new();
        let gui = screen_gui(&mut m);
        let list = m.create(C::UIListLayout, gui).unwrap();
        set(&mut m, list, "Padding", Value::UDim2([0., 5., 0., 0.]));
        let pad = m.create(C::UIPadding, gui).unwrap();
        set(&mut m, pad, "PaddingTop", Value::UDim2([0., 10., 0., 0.]));
        let a = m.create(C::TextLabel, gui).unwrap();
        let b = m.create(C::TextButton, gui).unwrap();
        set(&mut m, a, "LayoutOrder", Value::Number(2.));
        set(&mut m, b, "LayoutOrder", Value::Number(1.));
        let items = screen(&m, [800., 600.]);
        assert_eq!(items[0].id, b);
        assert_eq!(items[0].rect[1], 10.);
        assert_eq!(items[1].rect[1], 65.);
    }

    #[test]
    fn scrolling_frame_clips_and_clamps() {
        let mut m = DataModel::new();
        let gui = screen_gui(&mut m);
        let s = m.create(C::ScrollingFrame, gui).unwrap();
        set(&mut m, s, "Size", Value::UDim2([0., 100., 0., 100.]));
        set(&mut m, s, "CanvasSize", Value::UDim2([0., 0., 0., 300.]));
        set(&mut m, s, "CanvasPosition", Value::Vector3([0., 999., 0.]));
        let f = m.create(C::Frame, s).unwrap();
        let items = screen(&m, [800., 600.]);
        assert_eq!(items[0].scroll, Some(([100., 300.], [0., 200.])));
        assert_eq!(items[1].id, f);
        assert_eq!(items[1].rect[1], -200.);
        assert_eq!(items[1].clip, [0., 0., 100., 100.]);
        assert!(hit(&items, [5., 5.], |i| i.id == f).is_none());
    }

    #[test]
    fn grid_scale_and_modifiers() {
        let mut m = DataModel::new();
        let gui = screen_gui(&mut m);
        let holder = m.create(C::Frame, gui).unwrap();
        set(&mut m, holder, "Size", Value::UDim2([0., 210., 0., 210.]));
        m.create(C::UIGridLayout, holder).unwrap();
        for _ in 0..3 {
            m.create(C::Frame, holder).unwrap();
        }
        let items = screen(&m, [800., 600.]);
        assert_eq!(items[1].rect, [0., 0., 100., 100.]);
        assert_eq!(items[2].rect, [105., 0., 100., 100.]);
        assert_eq!(items[3].rect, [0., 105., 100., 100.]);
        let scale = m.create(C::UIScale, holder).unwrap();
        set(&mut m, scale, "Scale", Value::Number(2.));
        m.create(C::UICorner, holder).unwrap();
        m.create(C::UIStroke, holder).unwrap();
        let items = screen(&m, [800., 600.]);
        assert_eq!(items[0].rect[2], 420.);
        assert_eq!(items[0].corner, 16.);
        assert_eq!(items[0].stroke.map(|s| s.thickness), Some(2.));
    }

    #[test]
    fn world_guis_follow_their_part_or_adornee() {
        let mut m = DataModel::new();
        let ws = m.service(C::Workspace);
        let part = m.create(C::Part, ws).unwrap();
        let board = m.create(C::BillboardGui, part).unwrap();
        assert_eq!(world_guis(&m), [(board, part)]);
        set(&mut m, board, "Enabled", Value::Bool(false));
        assert!(world_guis(&m).is_empty());
    }

    #[test]
    fn gui_properties_survive_save_and_load() {
        let mut m = DataModel::new();
        let gui = screen_gui(&mut m);
        let f = m.create(C::TextBox, gui).unwrap();
        set(&mut m, f, "Size", Value::UDim2([1., -2., 3., -4.]));
        let loaded = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
        let gui = loaded.children(loaded.service(C::StarterGui))[0];
        let f = loaded.children(gui)[0];
        assert_eq!(udim2(&loaded, f, "Size"), [1., -2., 3., -4.]);
    }
}
