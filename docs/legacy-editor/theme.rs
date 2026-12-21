//! Purna visual identity: dark graphite surfaces with a single blue accent.

use bevy_egui::egui::{self, Color32, CornerRadius, Stroke};

/// The single vivid accent color of the Purna brand.
pub const ACCENT: Color32 = Color32::from_rgb(0x2f, 0x6b, 0xff);
/// Window / central background.
pub const BG: Color32 = Color32::from_rgb(0x14, 0x16, 0x1a);
/// Panel background.
pub const PANEL: Color32 = Color32::from_rgb(0x18, 0x1b, 0x1f);
/// Raised control background.
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x29, 0x2d);
/// Primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe8, 0xec);
/// Secondary text.
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8d, 0x93, 0xa0);

/// Applies the Purna theme to an egui context.
pub fn apply(ctx: &egui::Context, light: bool) {
    egui_extras::install_image_loaders(ctx);
    if light {
        let mut visuals = egui::Visuals::light();
        visuals.selection.bg_fill = ACCENT.gamma_multiply(0.3);
        visuals.selection.stroke = Stroke::new(1.0, ACCENT);
        visuals.hyperlink_color = ACCENT;
        ctx.set_visuals(visuals);
        return;
    }
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.faint_bg_color = RAISED;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_rgb(56, 61, 68);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    let radius = CornerRadius::same(3);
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

/// Viewport clear color as a Bevy color (sky fallback)..
pub const BG_BEVY: bevy::prelude::Color = bevy::prelude::Color::srgb(0.78, 0.88, 0.98);
