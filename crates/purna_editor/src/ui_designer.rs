//! Visual GUI design tools: resize handles, snapping, alignment, anchors, units and screen
//! size previews. Every change goes through the normal undo history.
use super::*;
use egui::{pos2, vec2, Rect};
use purna_core::gui;
use purna_core::gui_edit::{self, Align};

/// Preview screen sizes; the first follows the viewport.
pub(super) const SCREENS: [(&str, [f32; 2]); 12] = [
    ("Viewport", [0., 0.]),
    ("1920 x 1080", [1920., 1080.]),
    ("1366 x 768", [1366., 768.]),
    ("Tablet 1024 x 768", [1024., 768.]),
    ("Phone 844 x 390", [844., 390.]),
    ("Phone 390 x 844", [390., 844.]),
    ("Android 360 x 800", [360., 800.]),
    ("Android 800 x 360", [800., 360.]),
    ("iPad 820 x 1180", [820., 1180.]),
    ("iPad 1180 x 820", [1180., 820.]),
    ("Ultrawide 3440 x 1440", [3440., 1440.]),
    ("Steam Deck 1280 x 800", [1280., 800.]),
];
const HANDLES: [[i8; 2]; 8] = [
    [-1, -1],
    [0, -1],
    [1, -1],
    [-1, 0],
    [1, 0],
    [-1, 1],
    [0, 1],
    [1, 1],
];

/// One object of a handle drag, with its values when the drag began.
#[derive(Clone, Copy)]
struct Item {
    id: InstanceId,
    position: [f32; 4],
    size: [f32; 4],
    /// Canvas rectangle.
    start: [f32; 4],
}
/// A handle drag over one object or a whole selection.
#[derive(Clone)]
struct Resize {
    handle: [i8; 2],
    items: Vec<Item>,
    /// Canvas bounds of all items.
    bounds: [f32; 4],
}
pub(super) struct Designer {
    pub screen: usize,
    pub touch: bool,
    pub snap: bool,
    resize: Option<Resize>,
    /// Screen position where a box selection started.
    marquee: Option<egui::Pos2>,
    /// Guide lines of the last snap: (vertical, canvas coordinate).
    pub guides: Vec<(bool, f32)>,
}
impl Default for Designer {
    fn default() -> Self {
        Self {
            screen: 0,
            touch: false,
            snap: true,
            resize: None,
            marquee: None,
            guides: vec![],
        }
    }
}

fn handle_point(r: Rect, [x, y]: [i8; 2]) -> egui::Pos2 {
    pos2(
        r.center().x + f32::from(x) * r.width() * 0.5,
        r.center().y + f32::from(y) * r.height() * 0.5,
    )
}
fn udim2(m: &DataModel, id: InstanceId, key: &str) -> Option<[f32; 4]> {
    match m.property(id, key) {
        Some(Value::UDim2(v)) => Some(*v),
        _ => None,
    }
}
fn anchor(m: &DataModel, id: InstanceId) -> [f32; 2] {
    let a = gui::vector(m, id, "AnchorPoint");
    [a[0], a[1]]
}

impl Editor {
    pub(super) fn gui_selection(&self) -> Vec<InstanceId> {
        self.selection_roots()
            .into_iter()
            .filter(|&id| {
                self.model.class(id).is_some_and(|c| c.is_gui_object()) && !self.model.locked(id)
            })
            .collect()
    }
    /// Product of the `UIScale`s above `id`; offsets are multiplied by it on screen.
    pub(super) fn gui_scale(&self, id: InstanceId) -> f32 {
        let mut scale = 1.;
        let mut parent = self.model.parent(id);
        while let Some(p) = parent {
            if let Some(&s) = self
                .model
                .children(p)
                .iter()
                .find(|&&child| self.model.class(child) == Some(C::UIScale))
            {
                scale *= gui::number(&self.model, s, "Scale", 1.).max(0.);
            }
            parent = self.model.parent(p);
        }
        scale.max(0.0001)
    }
    /// Use the same padded, scrolled coordinate space as the layout engine.
    fn parent_rect(&self, layers: &[purna_hud::Layer], id: InstanceId) -> [f32; 4] {
        if let Some(area) = purna_hud::parent_area(layers, id) {
            return area;
        }
        self.model
            .parent(id)
            .and_then(|p| purna_hud::canvas_rect(layers, p))
            .unwrap_or_else(|| {
                let [w, h] = purna_hud::screen_canvas(layers);
                [0., 0., w, h]
            })
    }
    /// Snap a moved or resized rectangle to its parent and siblings; returns the correction.
    pub(super) fn gui_snap(
        &mut self,
        layers: &[purna_hud::Layer],
        id: InstanceId,
        rect: [f32; 4],
    ) -> [f32; 2] {
        let mut out = [0.; 2];
        if !self.designer.snap {
            return out;
        }
        let mut targets = vec![self.parent_rect(layers, id)];
        if let Some(parent) = self.model.parent(id) {
            targets.extend(
                self.model
                    .children(parent)
                    .iter()
                    .filter(|&&c| c != id && !self.selected(c))
                    .filter_map(|&c| purna_hud::canvas_rect(layers, c)),
            );
        }
        for (axis, slot) in out.iter_mut().enumerate() {
            if let Some((shift, line)) = gui_edit::snap(rect, &targets, axis, 6.) {
                *slot = shift;
                self.designer.guides.push((axis == 0, line));
            }
        }
        out
    }
    /// Drag a resize handle of the selected object. Returns true while it owns the pointer.
    pub(super) fn resize_gui(
        &mut self,
        layers: &[purna_hud::Layer],
        response: &egui::Response,
        ui: &Ui,
    ) -> bool {
        let (origin, pointer, down) = ui.input(|i| {
            (
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
            )
        });
        if response.drag_started_by(egui::PointerButton::Primary) {
            self.designer.resize = origin.and_then(|at| self.grab_handle(layers, at));
        }
        let Some(drag) = self.designer.resize.clone() else {
            return false;
        };
        if let (Some(a), Some(b)) = (origin, pointer) {
            if let Some(delta) = purna_hud::canvas_delta(layers, drag.items[0].id, a, b) {
                self.drag_handle(layers, &drag, delta);
            }
        }
        if !down {
            self.designer.resize = None;
            self.designer.guides.clear();
        }
        true
    }
    /// The screen rectangle that carries the handles: the whole GUI selection.
    fn handle_frame(&self, layers: &[purna_hud::Layer]) -> Option<Rect> {
        self.gui_selection()
            .into_iter()
            .filter_map(|id| purna_hud::screen_rect(layers, id))
            .reduce(Rect::union)
    }
    fn grab_handle(&self, layers: &[purna_hud::Layer], at: egui::Pos2) -> Option<Resize> {
        let frame = self.handle_frame(layers)?;
        let handle = HANDLES
            .into_iter()
            .find(|&h| handle_point(frame, h).distance(at) <= 8.)?;
        let items: Vec<Item> = self
            .gui_selection()
            .into_iter()
            .filter_map(|id| {
                Some(Item {
                    id,
                    position: udim2(&self.model, id, "Position")?,
                    size: udim2(&self.model, id, "Size")?,
                    start: purna_hud::canvas_rect(layers, id)?,
                })
            })
            .collect();
        let bounds = gui_edit::bounds(items.iter().map(|i| i.start))?;
        Some(Resize {
            handle,
            items,
            bounds,
        })
    }
    /// Applies a canvas-space drag of `delta` to the grabbed handle.
    fn drag_handle(&mut self, layers: &[purna_hud::Layer], drag: &Resize, mut delta: [f32; 2]) {
        let Resize {
            handle,
            ref items,
            bounds,
        } = *drag;
        let stretched = |delta: [f32; 2]| {
            let mut moved = bounds;
            for axis in 0..2 {
                let d = delta[axis];
                match handle[axis] {
                    1 => moved[axis + 2] += d,
                    -1 => {
                        moved[axis] += d;
                        moved[axis + 2] -= d;
                    }
                    _ => {}
                }
                moved[axis + 2] = moved[axis + 2].max(1.);
            }
            moved
        };
        self.designer.guides.clear();
        // Snap only the edge being dragged.
        let moved = stretched(delta);
        let mut edge = moved;
        for axis in 0..2 {
            if handle[axis] != 0 {
                edge[axis] += if handle[axis] > 0 {
                    moved[axis + 2]
                } else {
                    0.
                };
                edge[axis + 2] = 0.;
            }
        }
        let shift = self.gui_snap(layers, items[0].id, edge);
        for axis in 0..2 {
            if handle[axis] != 0 {
                delta[axis] += shift[axis];
            }
        }
        for item in items {
            let scale = self.gui_scale(item.id);
            let anchor = anchor(&self.model, item.id);
            let (p, s) = if items.len() == 1 {
                gui_edit::resize(
                    item.position,
                    item.size,
                    anchor,
                    handle,
                    delta.map(|d| d / scale),
                    [item.start[2] / scale, item.start[3] / scale],
                )
            } else {
                let next = gui_edit::scale_in(item.start, bounds, stretched(delta));
                gui_edit::refit(item.position, item.size, anchor, item.start, next, scale)
            };
            self.set_udim2(item.id, "Position", p);
            self.set_udim2(item.id, "Size", s);
        }
    }
    /// Shift-drag on empty canvas selects every GUI object inside the box.
    pub(super) fn marquee_gui(
        &mut self,
        layers: &[purna_hud::Layer],
        response: &egui::Response,
        ui: &Ui,
    ) -> bool {
        let (origin, pointer, down, shift) = ui.input(|i| {
            (
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.modifiers.shift,
            )
        });
        if response.drag_started_by(egui::PointerButton::Primary) && shift {
            self.designer.marquee = origin.filter(|&at| {
                !self.gui_selection().is_empty()
                    && purna_hud::picks(&self.model, layers, Some(at))
                        .top
                        .is_none()
            });
        }
        let Some(from) = self.designer.marquee else {
            return false;
        };
        if let Some(to) = pointer {
            let area = Rect::from_two_pos(from, to);
            ui.painter().rect_stroke(
                area,
                0.,
                (1., Color32::LIGHT_BLUE),
                egui::StrokeKind::Inside,
            );
            if !down {
                self.select_within(layers, area);
            }
        }
        if !down {
            self.designer.marquee = None;
        }
        true
    }
    pub(super) fn select_within(&mut self, layers: &[purna_hud::Layer], area: Rect) {
        let mut stack = vec![self.model.service(C::StarterGui)];
        let mut found = vec![];
        while let Some(id) = stack.pop() {
            stack.extend(self.model.children(id));
            let gui = self.model.class(id).is_some_and(|c| c.is_gui_object());
            if gui && purna_hud::screen_rect(layers, id).is_some_and(|r| area.contains_rect(r)) {
                found.push(id);
            }
        }
        found.sort();
        self.select(None, false);
        for id in found {
            self.select(Some(id), self.selection.is_some());
        }
    }
    pub(super) fn set_udim2(&mut self, id: InstanceId, key: &str, value: [f32; 4]) {
        if udim2(&self.model, id, key) == Some(value) {
            return;
        }
        match self.model.set_property(id, key, Value::UDim2(value)) {
            Ok(()) => self.session.dirty = true,
            Err(e) => self.panes.error(e.to_string()),
        }
    }
    /// Align several objects within their common bounds, or one object within its parent.
    pub(super) fn align_gui(&mut self, layers: &[purna_hud::Layer], how: Align) {
        let items: Vec<_> = self
            .gui_selection()
            .into_iter()
            .filter_map(|id| Some((id, purna_hud::canvas_rect(layers, id)?)))
            .collect();
        let Some(&(first, _)) = items.first() else {
            return;
        };
        let bounds = if items.len() == 1 {
            self.parent_rect(layers, first)
        } else {
            let mut lo = [f32::MAX; 2];
            let mut hi = [f32::MIN; 2];
            for (_, r) in &items {
                for axis in 0..2 {
                    lo[axis] = lo[axis].min(r[axis]);
                    hi[axis] = hi[axis].max(r[axis] + r[axis + 2]);
                }
            }
            [lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1]]
        };
        for (id, rect) in items {
            let delta = gui_edit::align(rect, bounds, how);
            let scale = self.gui_scale(id);
            if let Some(mut p) = udim2(&self.model, id, "Position") {
                p[1] += delta[0] / scale;
                p[3] += delta[1] / scale;
                self.set_udim2(id, "Position", p);
            }
        }
    }
    pub(super) fn anchor_gui(&mut self, layers: &[purna_hud::Layer], to: [f32; 2]) {
        for id in self.gui_selection() {
            let (Some(rect), Some(p)) = (
                purna_hud::canvas_rect(layers, id),
                udim2(&self.model, id, "Position"),
            ) else {
                continue;
            };
            let scale = self.gui_scale(id);
            let size = [rect[2] / scale, rect[3] / scale];
            let position = gui_edit::reanchor(p, anchor(&self.model, id), to, size);
            let value = Value::Vector3([to[0], to[1], 0.]);
            match self.model.set_property(id, "AnchorPoint", value) {
                Ok(()) => self.set_udim2(id, "Position", position),
                Err(e) => self.panes.error(e.to_string()),
            }
        }
    }
    pub(super) fn convert_gui(&mut self, layers: &[purna_hud::Layer], scale: bool) {
        for id in self.gui_selection() {
            let Some(parent) = purna_hud::parent_area(layers, id) else {
                continue;
            };
            let factor = self.gui_scale(id);
            let size = [parent[2] / factor, parent[3] / factor];
            if size.iter().any(|&n| n < 1.) {
                continue;
            }
            for key in ["Position", "Size"] {
                if let Some(u) = udim2(&self.model, id, key) {
                    let next = if scale {
                        gui_edit::to_scale(u, size)
                    } else {
                        gui_edit::to_offset(u, size)
                    };
                    self.set_udim2(id, key, next);
                }
            }
        }
    }
    /// Create an object under the selected GUI (or a new ScreenGui) and select it.
    pub(super) fn insert_gui(&mut self, class: C) {
        let parent = self
            .selection
            .filter(|&id| self.model.class(id).is_some_and(|c| c.accepts_child(class)))
            .or_else(|| {
                let starter = self.model.service(C::StarterGui);
                let screen = self
                    .model
                    .children(starter)
                    .iter()
                    .copied()
                    .find(|&c| self.model.class(c) == Some(C::ScreenGui));
                screen.or_else(|| self.model.create(C::ScreenGui, starter).ok())
            });
        let Some(parent) = parent else {
            return;
        };
        match self.model.create(class, parent) {
            Ok(id) => {
                self.set_udim2(id, "Size", [0., 200., 0., 60.]);
                self.set_udim2(id, "Position", [0., 40., 0., 40.]);
                self.session.dirty = true;
                self.select(Some(id), false);
            }
            Err(e) => self.panes.error(e.to_string()),
        }
    }
    /// Undo from inside a frame: commit the open edit first so the undo is not recorded.
    fn undo_step(&mut self, redo: bool) {
        self.checkpoint();
        self.undo(redo);
        self.model.begin_edit();
    }
    /// Handles, guides and the floating tool panel. Returns true when the pointer is on it.
    pub(super) fn designer_panel(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        layers: &[purna_hud::Layer],
    ) -> bool {
        let selection = self.gui_selection();
        let starter = self.model.service(C::StarterGui);
        let editing_gui = !selection.is_empty()
            || self
                .selection
                .is_some_and(|id| id == starter || self.model.class(id) == Some(C::ScreenGui));
        if !editing_gui {
            return false;
        }
        let painter = ui.painter_at(view);
        let [w, h] = purna_hud::screen_canvas(layers);
        if self.designer.screen != 0 {
            let frame = Rect::from_min_max(
                purna_hud::screen_point(layers, [0., 0.]),
                purna_hud::screen_point(layers, [w, h]),
            );
            painter.rect_stroke(frame, 0., (1.5, Color32::YELLOW), egui::StrokeKind::Outside);
        }
        if let Some(r) = self.handle_frame(layers) {
            if selection.len() > 1 {
                painter.rect_stroke(r, 0., (1., Color32::BLUE), egui::StrokeKind::Outside);
            }
            for handle in HANDLES {
                let at = Rect::from_center_size(handle_point(r, handle), vec2(8., 8.));
                painter.rect_filled(at, 1., Color32::WHITE);
                painter.rect_stroke(at, 1., (1., Color32::BLUE), egui::StrokeKind::Inside);
            }
        }
        for &(vertical, line) in &self.designer.guides {
            let (a, b) = if vertical {
                ([line, 0.], [line, h])
            } else {
                ([0., line], [w, line])
            };
            painter.line_segment(
                [
                    purna_hud::screen_point(layers, a),
                    purna_hud::screen_point(layers, b),
                ],
                (1., Color32::from_rgb(255, 0, 180)),
            );
        }
        let area = egui::Area::new(egui::Id::new("ui-designer"))
            .fixed_pos(view.left_top() + vec2(10., 56.))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    egui::ComboBox::from_id_salt("ui-screen")
                        .selected_text(SCREENS[self.designer.screen].0)
                        .show_ui(ui, |ui| {
                            for (i, (name, _)) in SCREENS.iter().enumerate() {
                                ui.selectable_value(&mut self.designer.screen, i, *name);
                            }
                        });
                    ui.checkbox(&mut self.designer.snap, "Snap");
                    ui.horizontal(|ui| {
                        for (label, class) in [
                            ("+Frame", C::Frame),
                            ("+Text", C::TextLabel),
                            ("+Button", C::TextButton),
                            ("+Image", C::ImageLabel),
                        ] {
                            if ui.button(label).clicked() {
                                self.insert_gui(class);
                            }
                        }
                    });
                    ui.add_enabled_ui(!self.gui_selection().is_empty(), |ui| {
                        ui.label("Align");
                        ui.horizontal(|ui| {
                            for (label, how) in [
                                ("Left", Align::Left),
                                ("Center", Align::CenterX),
                                ("Right", Align::Right),
                                ("Top", Align::Top),
                                ("Middle", Align::CenterY),
                                ("Bottom", Align::Bottom),
                            ] {
                                if ui.button(label).clicked() {
                                    self.align_gui(layers, how);
                                }
                            }
                        });
                        ui.label("Anchor");
                        for y in [0., 0.5, 1.] {
                            ui.horizontal(|ui| {
                                for x in [0., 0.5, 1.] {
                                    if ui.button(format!("{x}, {y}")).clicked() {
                                        self.anchor_gui(layers, [x, y]);
                                    }
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            if ui.button("To Scale").clicked() {
                                self.convert_gui(layers, true);
                            }
                            if ui.button("To Offset").clicked() {
                                self.convert_gui(layers, false);
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        for (label, redo) in [("Undo", false), ("Redo", true)] {
                            if ui.button(label).clicked() {
                                self.undo_step(redo);
                            }
                        }
                    });
                });
            });
        ui.input(|i| i.pointer.interact_pos())
            .is_some_and(|p| area.response.rect.contains(p))
    }
}

#[test]
fn conversion_preserves_geometry_in_a_padded_scrolling_canvas() {
    let mut e = Editor {
        model: DataModel::new(),
        ..Default::default()
    };
    e.insert_gui(C::ScrollingFrame);
    let panel = e.selection.unwrap();
    e.set_udim2(panel, "Size", [0., 400., 0., 300.]);
    e.set_udim2(panel, "CanvasSize", [0., 600., 0., 800.]);
    let pad = e.model.create(C::UIPadding, panel).unwrap();
    e.set_udim2(pad, "PaddingLeft", [0.1, 20., 0., 0.]);
    e.set_udim2(pad, "PaddingTop", [0., 40., 0., 0.]);
    e.model
        .set_property(panel, "CanvasPosition", Value::Vector3([10., 20., 0.]))
        .unwrap();
    e.insert_gui(C::TextButton);
    let button = e.selection.unwrap();
    assert_eq!(e.model.parent(button), Some(panel));
    let layers = |m: &DataModel| {
        purna_hud::preview_layers(
            m,
            purna_renderer::Camera::default(),
            Rect::from_min_size(pos2(0., 0.), vec2(800., 600.)),
            Some([800., 600.]),
            |_, _, _| None,
        )
    };
    let before = purna_hud::canvas_rect(&layers(&e.model), button).unwrap();
    for scale in [true, false] {
        e.convert_gui(&layers(&e.model), scale);
        let rect = purna_hud::canvas_rect(&layers(&e.model), button).unwrap();
        for (a, b) in rect.into_iter().zip(before) {
            assert!((a - b).abs() < 0.01, "{rect:?} vs {before:?}");
        }
        let size = udim2(&e.model, button, "Size").unwrap();
        assert_eq!(size[1] == 0., scale);
    }
}

#[test]
fn designer_builds_a_menu_with_undo_and_redo() {
    let mut e = Editor {
        model: DataModel::new(),
        ..Default::default()
    };
    e.model.begin_edit();
    e.insert_gui(C::TextButton);
    e.checkpoint();
    let button = e.selection.expect("inserted");
    let view = Rect::from_min_size(pos2(0., 0.), vec2(800., 600.));
    let layers = |m: &DataModel| {
        purna_hud::preview_layers(
            m,
            purna_renderer::Camera::default(),
            view,
            Some([1920., 1080.]),
            |_, _, _| None,
        )
    };
    let built = layers(&e.model);
    assert_eq!(purna_hud::screen_canvas(&built), [1920., 1080.]);
    e.model.begin_edit();
    e.align_gui(&built, Align::CenterX);
    e.anchor_gui(&layers(&e.model), [0.5, 0.]);
    e.convert_gui(&layers(&e.model), true);
    e.checkpoint();
    let rect = purna_hud::canvas_rect(&layers(&e.model), button).expect("rect");
    assert!((rect[0] + rect[2] * 0.5 - 960.).abs() < 1., "{rect:?}");
    assert_eq!(udim2(&e.model, button, "Position").map(|p| p[1]), Some(0.));
    let moved = udim2(&e.model, button, "Position");
    e.undo(false);
    assert_ne!(udim2(&e.model, button, "Position"), moved);
    e.undo(true);
    assert_eq!(udim2(&e.model, button, "Position"), moved);
}

#[test]
fn designer_box_selects_and_resizes_several_objects_together() {
    let mut e = Editor {
        model: DataModel::new(),
        ..Default::default()
    };
    e.model.begin_edit();
    e.insert_gui(C::Frame);
    let first = e.selection.expect("first");
    e.select(e.model.parent(first), false);
    e.insert_gui(C::Frame);
    let second = e.selection.expect("second");
    e.set_udim2(second, "Position", [0., 400., 0., 200.]);
    let view = Rect::from_min_size(pos2(0., 0.), vec2(800., 600.));
    let layers = purna_hud::preview_layers(
        &e.model,
        purna_renderer::Camera::default(),
        view,
        None,
        |_, _, _| None,
    );
    e.select_within(&layers, view);
    assert_eq!(e.gui_selection().len(), 2);
    let frame = e.handle_frame(&layers).expect("bounds");
    let drag = e
        .grab_handle(&layers, frame.right_bottom())
        .expect("corner handle");
    let before = drag.bounds;
    e.designer.snap = false;
    // Double the group: both sizes and the gap between them double.
    e.drag_handle(&layers, &drag, [before[2], before[3]]);
    assert_eq!(udim2(&e.model, first, "Size"), Some([0., 400., 0., 120.]));
    assert_eq!(udim2(&e.model, second, "Size"), Some([0., 400., 0., 120.]));
    assert_eq!(
        udim2(&e.model, second, "Position"),
        Some([0., 760., 0., 360.])
    );
    e.select_within(&layers, Rect::from_min_size(pos2(0., 0.), vec2(1., 1.)));
    assert!(e.gui_selection().is_empty());
}
