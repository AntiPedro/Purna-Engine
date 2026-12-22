//! Hand-drawn widgets of the Purna design system (ported from Sentez).
//!
//! Everything here reads colours from [`theme::pal`], uses the shared corner
//! radii and Lucide line icons, and gives the pointing-hand cursor through the
//! global `interact_cursor` visual. Panels compose these instead of reaching for
//! raw `egui` buttons so the whole editor keeps one look.

use crate::theme::{self, Pal};
use egui::{
    vec2, Align2, Color32, CornerRadius, FontId, Frame, Image, Margin, Rect, Response, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

/// Rounds a float radius into egui's integer corner radius.
pub fn cr(r: f32) -> CornerRadius {
    CornerRadius::same(r.round().clamp(0.0, 255.0) as u8)
}

/// Embedded Lucide icons (ISC licence, see `data/ASSETS-LICENSES.md`).
fn lucide(name: &str) -> &'static [u8] {
    macro_rules! icons {
        ($($n:literal),* $(,)?) => {
            match name {
                $($n => include_bytes!(concat!("../../../assets/icons/lucide/", $n, ".svg")),)*
                _ => include_bytes!("../../../assets/icons/lucide/circle-alert.svg"),
            }
        };
    }
    icons!(
        "arrow-up",
        "bug",
        "check",
        "chevron-down",
        "chevron-right",
        "circle-alert",
        "circle-stop",
        "code-xml",
        "copy",
        "folder",
        "layout-panel-left",
        "loader-circle",
        "moon",
        "pause",
        "pencil",
        "play",
        "plus",
        "refresh-cw",
        "search",
        "settings",
        "sparkles",
        "square",
        "sun",
        "terminal",
        "trash-2",
        "wrap-text",
        "wrench",
        "x",
    )
}

/// Paints a Lucide icon tinted with `color` into `rect`.
pub fn paint_icon(ui: &Ui, rect: Rect, name: &str, color: Color32) {
    Image::from_bytes(format!("bytes://lucide/{name}.svg"), lucide(name))
        .tint(color)
        .paint_at(ui, rect);
}

fn paint_icon_rot(ui: &Ui, rect: Rect, name: &str, color: Color32, angle: f32) {
    Image::from_bytes(format!("bytes://lucide/{name}.svg"), lucide(name))
        .tint(color)
        .rotate(angle, Vec2::splat(0.5))
        .paint_at(ui, rect);
}

/// A spinning loader that keeps the UI repainting while visible.
pub fn spinner(ui: &Ui, rect: Rect, color: Color32) {
    let t = ui.input(|i| i.time) as f32;
    paint_icon_rot(ui, rect, "loader-circle", color, t * 6.0);
    ui.ctx().request_repaint();
}

/// A static icon laid out inline.
pub fn icon(ui: &mut Ui, name: &str, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui, rect, name, color);
    resp
}

/// Square icon button with a rounded hover plate.
pub fn icon_btn(ui: &mut Ui, name: &str, box_sz: f32, icon_sz: f32, active: bool) -> Response {
    icon_btn_c(ui, name, box_sz, icon_sz, active, None)
}

/// [`icon_btn`] with an explicit icon colour (e.g. red for Stop).
pub fn icon_btn_c(
    ui: &mut Ui,
    name: &str,
    box_sz: f32,
    icon_sz: f32,
    active: bool,
    tint: Option<Color32>,
) -> Response {
    let p = theme::pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(box_sz), Sense::click());
    let hot = resp.hovered() && ui.is_enabled();
    if active || hot {
        ui.painter().rect_filled(rect, cr(box_sz * 0.32), p.hover);
    }
    let color = tint.unwrap_or(if hot || active { p.fg } else { p.muted });
    paint_icon(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(icon_sz)),
        name,
        color,
    );
    resp
}

/// Round ink disc with an icon: the primary transport action.
pub fn ink_disc(ui: &mut Ui, name: &str, size: f32) -> Response {
    let p = theme::pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hot = resp.hovered() && ui.is_enabled();
    ui.painter().circle_filled(
        rect.center(),
        size / 2.0,
        if hot { Pal::alpha(p.ink, 225) } else { p.ink },
    );
    paint_icon(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(size * 0.5)),
        name,
        p.ink_fg,
    );
    resp
}

/// A Lucide icon as an `egui::Image`, for use inside buttons and menus.
pub fn image(name: &str, size: f32, color: Color32) -> Image<'static> {
    Image::from_bytes(format!("bytes://lucide/{name}.svg"), lucide(name))
        .tint(color)
        .fit_to_exact_size(Vec2::splat(size))
}

/// Button flavours of the design system.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Solid ink fill: the one main action of a surface.
    Primary,
    /// Hairline border, transparent fill.
    Outline,
    /// No border until hovered.
    Ghost,
}

/// Pill-shaped text button with an optional leading icon.
pub fn button(ui: &mut Ui, label: &str, icon_name: Option<&str>, kind: Kind) -> Response {
    let p = theme::pal();
    let font = theme::font_m(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE);
    let (pad, h, isz, gap) = (14.0, 30.0, 15.0, 6.0);
    let mut w = pad * 2.0 + galley.size().x;
    if icon_name.is_some() {
        w += isz + if label.is_empty() { 0.0 } else { gap };
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let hot = resp.hovered() && ui.is_enabled();
    let (bg, fg, border) = match kind {
        Kind::Primary => (
            if hot { Pal::alpha(p.ink, 225) } else { p.ink },
            p.ink_fg,
            None,
        ),
        Kind::Outline => (
            if hot { p.surface } else { Color32::TRANSPARENT },
            p.fg,
            Some(p.line),
        ),
        Kind::Ghost => (if hot { p.hover } else { Color32::TRANSPARENT }, p.fg, None),
    };
    ui.painter().rect_filled(rect, cr(h / 2.0), bg);
    if let Some(b) = border {
        ui.painter().rect_stroke(
            rect,
            cr(h / 2.0),
            Stroke::new(1.0_f32, b),
            StrokeKind::Inside,
        );
    }
    let mut x = rect.left() + pad;
    if let Some(n) = icon_name {
        paint_icon(
            ui,
            Rect::from_center_size(egui::pos2(x + isz / 2.0, rect.center().y), Vec2::splat(isz)),
            n,
            fg,
        );
        x += isz + if label.is_empty() { 0.0 } else { gap };
    }
    if !label.is_empty() {
        ui.painter().text(
            egui::pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    }
    resp
}

/// Rounded search box: magnifier, frameless text edit and a clear button.
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str) -> Response {
    let p = theme::pal();
    let id = ui.id().with(("kit-search", hint));
    let focused = ui.memory(|m| m.has_focus(id));
    let mut out = None;
    Frame::new()
        .fill(p.side)
        .stroke(Stroke::new(
            1.0_f32,
            if focused {
                Pal::alpha(p.fg, 110)
            } else {
                p.line
            },
        ))
        .corner_radius(cr(theme::R_CONTROL as f32))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                icon(ui, "search", 14.0, p.muted);
                let clearable = !text.is_empty();
                let width = ui.available_width() - if clearable { 24.0 } else { 0.0 };
                let mut r = ui.add(
                    egui::TextEdit::singleline(text)
                        .id(id)
                        .frame(false)
                        .margin(Margin::symmetric(0, 3))
                        .hint_text(egui::RichText::new(hint).color(p.muted))
                        .desired_width(width.max(20.0)),
                );
                if clearable && icon_btn(ui, "x", 20.0, 12.0, false).clicked() {
                    text.clear();
                    r.mark_changed();
                    r.request_focus();
                }
                out = Some(r);
            });
        });
    out.expect("search field always renders its text edit")
}

/// Compact on/off switch.
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let p = theme::pal();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(34.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.12);
    ui.painter()
        .rect_filled(rect, cr(10.0), if *on { p.ink } else { p.hover });
    if !*on {
        ui.painter().rect_stroke(
            rect,
            cr(10.0),
            Stroke::new(1.0_f32, p.line),
            StrokeKind::Inside,
        );
    }
    let x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), t);
    ui.painter().circle_filled(
        egui::pos2(x, rect.center().y),
        7.0,
        if *on { p.ink_fg } else { p.muted },
    );
    resp
}

/// Total width of a [`segmented`] control for the given labels.
pub fn segmented_width(ui: &Ui, labels: &[&str]) -> f32 {
    labels.iter().map(|l| segment_width(ui, l)).sum::<f32>() + 4.0
}

fn segment_width(ui: &Ui, label: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(label.to_owned(), theme::font_m(12.5), Color32::WHITE)
        .size()
        .x
        + 26.0
}

/// Segmented pill selector. Returns `true` when the value changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, cur: &mut T, opts: &[(T, &str)]) -> bool {
    let p = theme::pal();
    let h = 26.0;
    let labels: Vec<&str> = opts.iter().map(|(_, l)| *l).collect();
    let total = segmented_width(ui, &labels);
    let (rect, _) = ui.allocate_exact_size(vec2(total, h + 4.0), Sense::hover());
    ui.painter().rect_filled(rect, cr(h / 2.0 + 2.0), p.surface);
    ui.painter().rect_stroke(
        rect,
        cr(h / 2.0 + 2.0),
        Stroke::new(1.0_f32, p.line),
        StrokeKind::Inside,
    );
    let mut changed = false;
    let mut x = rect.left() + 2.0;
    for (value, label) in opts {
        let w = segment_width(ui, label);
        let r = Rect::from_min_size(egui::pos2(x, rect.top() + 2.0), vec2(w, h));
        let resp = ui.interact(r, ui.id().with(("seg", *label)), Sense::click());
        let active = *cur == *value;
        if active {
            ui.painter().rect_filled(r, cr(h / 2.0), p.bg);
            ui.painter().rect_stroke(
                r,
                cr(h / 2.0),
                Stroke::new(1.0_f32, Pal::alpha(p.line, 200)),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(r, cr(h / 2.0), Pal::alpha(p.hover, 140));
        }
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            *label,
            theme::font_m(12.5),
            if active || resp.hovered() {
                p.fg
            } else {
                p.muted
            },
        );
        if resp.clicked() && !active {
            *cur = *value;
            changed = true;
        }
        x += w;
    }
    changed
}

/// Small muted caption above a group of controls.
pub fn caption(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::font_sb(11.5))
            .color(theme::pal().muted),
    );
}

/// Full-height hairline between two groups of toolbar controls.
pub fn vline(ui: &mut Ui, height: f32) {
    let p = theme::pal();
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, height), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [
            egui::pos2(x, rect.top() + 4.0),
            egui::pos2(x, rect.bottom() - 4.0),
        ],
        Stroke::new(1.0_f32, p.line),
    );
}

/// Pill-shaped label that can be clicked (suggestions, status items).
pub fn chip(ui: &mut Ui, text: &str, icon_name: Option<&str>) -> Response {
    let p = theme::pal();
    let font: FontId = theme::font_m(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), p.fg);
    let isz = 13.0;
    let mut w = galley.size().x + 24.0;
    if icon_name.is_some() {
        w += isz + 6.0;
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
    ui.painter().rect_filled(
        rect,
        cr(14.0),
        if resp.hovered() { p.hover } else { p.surface },
    );
    ui.painter().rect_stroke(
        rect,
        cr(14.0),
        Stroke::new(1.0_f32, p.line),
        StrokeKind::Inside,
    );
    let mut x = rect.left() + 12.0;
    if let Some(n) = icon_name {
        paint_icon(
            ui,
            Rect::from_center_size(egui::pos2(x + isz / 2.0, rect.center().y), Vec2::splat(isz)),
            n,
            p.muted,
        );
        x += isz + 6.0;
    }
    ui.painter().text(
        egui::pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        p.fg,
    );
    resp
}

/// Rounded card used for grouped content (assistant settings, tool review).
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = theme::pal();
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.line))
        .corner_radius(cr(14.0))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}
