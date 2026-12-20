//! Purna visual identity: dark graphite surfaces with a single violet accent.

use purna_engine::gui::egui::{self, Color32, CornerRadius, Stroke};

/// The single vivid accent color of the Purna brand.
pub const ACCENT: Color32 = Color32::from_rgb(0x7c, 0x5c, 0xff);
/// Window / central background.
pub const BG: Color32 = Color32::from_rgb(0x14, 0x16, 0x1a);
/// Panel background.
pub const PANEL: Color32 = Color32::from_rgb(0x1b, 0x1e, 0x24);
/// Raised control background.
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x2a, 0x32);
/// Primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe8, 0xec);
/// Secondary text.
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8d, 0x93, 0xa0);

/// Applies the Purna dark theme to an egui context.
pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.faint_bg_color = RAISED;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    let radius = CornerRadius::same(6);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = radius;
    }
    v.widgets.inactive.weak_bg_fill = RAISED;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x32, 0x37, 0x42);
    v.widgets.active.weak_bg_fill = ACCENT.gamma_multiply(0.7);
    ctx.set_visuals(v);
}

/// Viewport clear color as a Bevy color (matches [`BG`]).
pub const BG_BEVY: purna_engine::prelude::Color =
    purna_engine::prelude::Color::srgb(0.078, 0.086, 0.102);
