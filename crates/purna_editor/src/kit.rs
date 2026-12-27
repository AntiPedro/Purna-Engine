//! Hand-drawn widgets of the Purna design system (Sentez v2).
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

/// Limit shared Studio controls to the theme radius.
pub fn cr(r: f32) -> CornerRadius {
    CornerRadius::same(r.round().clamp(0.0, f32::from(theme::R_CONTROL)) as u8)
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

/// Eases a boolean state over the design system's standard 140 ms. Returns
/// 0.0..=1.0 and keeps the UI repainting only while the value is moving.
pub fn ease(ctx: &egui::Context, id: egui::Id, on: bool) -> f32 {
    ctx.animate_bool_with_time_and_easing(id, on, 0.14, egui::emath::easing::cubic_out)
}

/// Linear blend of two colours (`t` = 0 gives `a`, 1 gives `b`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// Same as [`paint_icon`] but rotated around its centre (radians).
pub fn paint_icon_rot(ui: &Ui, rect: Rect, name: &str, color: Color32, angle: f32) {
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
    let t = ease(ui.ctx(), resp.id.with("hot"), hot);
    let on = ease(ui.ctx(), resp.id.with("on"), active);
    let plate = t.max(on);
    if plate > 0.01 {
        ui.painter().rect_filled(
            rect,
            cr(box_sz * 0.32),
            Pal::alpha(p.hover, (plate * 255.0) as u8),
        );
    }
    let color = tint.unwrap_or_else(|| mix(p.muted, p.fg, plate));
    paint_icon(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(icon_sz * (1.0 + 0.06 * t))),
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
    let t = ease(ui.ctx(), resp.id.with("hot"), hot);
    let down = ease(
        ui.ctx(),
        resp.id.with("down"),
        resp.is_pointer_button_down_on() && ui.is_enabled(),
    );
    let radius = size / 2.0 * (1.0 + 0.05 * t - 0.06 * down);
    let fill = mix(p.ink, Pal::alpha(p.ink, 215), t);
    ui.painter().circle_filled(
        rect.center(),
        radius,
        if ui.is_enabled() {
            fill
        } else {
            Pal::alpha(p.ink, 70)
        },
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

/// Compact text button with an optional leading icon.
pub fn button(ui: &mut Ui, label: &str, icon_name: Option<&str>, kind: Kind) -> Response {
    let p = theme::pal();
    let font = theme::font_m(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE);
    let (pad, h, isz, gap) = (9.0, 26.0, 14.0, 5.0);
    let mut w = pad * 2.0 + galley.size().x;
    if icon_name.is_some() {
        w += isz + if label.is_empty() { 0.0 } else { gap };
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let hot = resp.hovered() && ui.is_enabled();
    let t = ease(ui.ctx(), resp.id.with("hot"), hot);
    let (bg, fg, border) = match kind {
        Kind::Primary => (mix(p.ink, Pal::alpha(p.ink, 220), t), p.ink_fg, None),
        Kind::Outline => (
            mix(Color32::TRANSPARENT, p.surface, t),
            p.fg,
            Some(mix(p.line, Pal::alpha(p.fg, 90), t)),
        ),
        Kind::Ghost => (mix(Color32::TRANSPARENT, p.hover, t), p.fg, None),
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
    let glow = ease(ui.ctx(), id.with("focus"), focused);
    let mut out = None;
    Frame::new()
        .fill(p.side)
        .stroke(Stroke::new(
            1.0_f32,
            mix(p.line, Pal::alpha(p.fg, 130), glow),
        ))
        .corner_radius(cr(theme::R_CONTROL as f32))
        .inner_margin(Margin::symmetric(10, 2))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 22.0;
            // `horizontal`, not `with_layout`: a layout call would claim the whole
            // remaining height of the panel and push every row below it out of view.
            ui.horizontal(|ui| {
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

/// Compact on/off switch with a sliding knob.
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let p = theme::pal();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(34.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ease(ui.ctx(), resp.id, *on);
    let hot = ease(ui.ctx(), resp.id.with("hot"), resp.hovered());
    ui.painter()
        .rect_filled(rect, cr(10.0), mix(mix(p.hover, p.surface, 0.0), p.ink, t));
    ui.painter().rect_stroke(
        rect,
        cr(10.0),
        Stroke::new(
            1.0_f32,
            mix(
                mix(p.line, Pal::alpha(p.fg, 90), hot),
                Color32::TRANSPARENT,
                t,
            ),
        ),
        StrokeKind::Inside,
    );
    let x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), t);
    ui.painter().circle_filled(
        egui::pos2(x, rect.center().y),
        7.0 - 0.6 * (1.0 - t),
        mix(p.muted, p.ink_fg, t),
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

/// Segmented pill selector with a sliding indicator. Returns `true` when the
/// value changed.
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
    // Lay the segments out first so the indicator can glide to the active one.
    let mut x = rect.left() + 2.0;
    let mut cells = Vec::with_capacity(opts.len());
    for (_, label) in opts {
        let w = segment_width(ui, label);
        cells.push(Rect::from_min_size(
            egui::pos2(x, rect.top() + 2.0),
            vec2(w, h),
        ));
        x += w;
    }
    let host = ui.id().with("segmented");
    let active_idx = opts.iter().position(|(v, _)| *v == *cur).unwrap_or(0);
    if let Some(target) = cells.get(active_idx) {
        let gx = ui
            .ctx()
            .animate_value_with_time(host.with("x"), target.left(), 0.18);
        let gw = ui
            .ctx()
            .animate_value_with_time(host.with("w"), target.width(), 0.18);
        let pill = Rect::from_min_size(egui::pos2(gx, target.top()), vec2(gw, h));
        ui.painter().rect_filled(pill, cr(h / 2.0), p.bg);
        ui.painter().rect_stroke(
            pill,
            cr(h / 2.0),
            Stroke::new(1.0_f32, Pal::alpha(p.line, 220)),
            StrokeKind::Inside,
        );
    }
    let mut changed = false;
    for (i, ((value, label), cell)) in opts.iter().zip(&cells).enumerate() {
        let resp = ui.interact(*cell, host.with(("seg", i)), Sense::click());
        let active = *cur == *value;
        let hot = ease(ui.ctx(), host.with(("hot", i)), resp.hovered() && !active);
        if hot > 0.01 {
            ui.painter()
                .rect_filled(*cell, cr(h / 2.0), Pal::alpha(p.hover, (hot * 140.0) as u8));
        }
        ui.painter().text(
            cell.center(),
            Align2::CENTER_CENTER,
            *label,
            theme::font_m(12.5),
            if active {
                p.fg
            } else {
                mix(p.muted, p.fg, hot)
            },
        );
        if resp.clicked() && !active {
            *cur = *value;
            changed = true;
        }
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
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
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

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ctx: &egui::Context, add: impl FnOnce(&mut Ui)) {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400., 600.))),
            ..Default::default()
        };
        let mut add = Some(add);
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if let Some(add) = add.take() {
                    add(ui)
                }
            });
        });
    }

    #[test]
    fn compact_controls_keep_square_corners_and_fit_command_row() {
        assert_eq!(super::cr(18.), egui::CornerRadius::same(3));
        assert_eq!(super::cr(0.), egui::CornerRadius::ZERO);
        let ctx = egui::Context::default();
        theme::apply(&ctx, false);
        run(&ctx, |ui| {
            let r = super::button(ui, "Run", Some("play"), super::Kind::Primary);
            assert!(r.rect.width() + ui.spacing().item_spacing.x + 14. <= 96.);
            assert!(r.rect.height() >= 24.);
        });
    }
    /// Regression: the search field used `with_layout`, which claimed the whole
    /// remaining panel height, so Explorer / Properties rows were pushed away.
    #[test]
    fn search_field_keeps_one_line_height() {
        let ctx = egui::Context::default();
        theme::apply(&ctx, false);
        let mut text = String::new();
        run(&ctx, |ui| {
            let top = ui.cursor().top();
            search_field(ui, &mut text, "Search");
            let used = ui.cursor().top() - top;
            assert!(used < 36.0, "search field consumed {used}px");
        });
    }

    #[test]
    fn segmented_selects_and_ease_is_bounded() {
        let ctx = egui::Context::default();
        theme::apply(&ctx, true);
        let mut cur = 0u8;
        run(&ctx, |ui| {
            assert!(!segmented(ui, &mut cur, &[(0, "A"), (1, "B")]));
            let t = ease(ui.ctx(), egui::Id::new("t"), true);
            assert!((0.0..=1.0).contains(&t));
        });
        assert_eq!(cur, 0);
    }
}
