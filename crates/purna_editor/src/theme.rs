//! Purna visual identity, based on the Sentez design language: a strict
//! black-and-white palette (dark / light), Inter typography, generous corner
//! radii, thin floating scroll bars and soft popup shadows.
//!
//! Every colour in the editor chrome comes from [`Pal`]; widgets never hard-code
//! their own greys, so switching theme restyles the whole application.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

static LIGHT: AtomicBool = AtomicBool::new(false);

/// Semantic colour palette. Fields are named after their role, not their value.
#[derive(Clone, Copy)]
pub struct Pal {
    /// Docked panel / window background.
    pub bg: Color32,
    /// Deepest surface: tab bars, text inputs, menu bar.
    pub side: Color32,
    /// Raised control and card background.
    pub surface: Color32,
    /// Hovered control background.
    pub hover: Color32,
    /// Hairlines and separators.
    pub line: Color32,
    /// Popup / window background.
    pub panel: Color32,
    /// Primary text.
    pub fg: Color32,
    /// Secondary text and idle icons.
    pub muted: Color32,
    /// Strong fill (primary buttons, active toggles).
    pub ink: Color32,
    /// Text drawn on top of `ink`.
    pub ink_fg: Color32,
    /// Destructive / error colour.
    pub red: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Pal {
    pub const fn new(dark: bool) -> Pal {
        if dark {
            Pal {
                bg: rgb(0x21, 0x21, 0x21),
                side: rgb(0x18, 0x18, 0x18),
                surface: rgb(0x2c, 0x2c, 0x2c),
                hover: rgb(0x38, 0x38, 0x38),
                line: rgb(0x3d, 0x3d, 0x3d),
                panel: rgb(0x2b, 0x2b, 0x2b),
                fg: rgb(0xf2, 0xf2, 0xf2),
                muted: rgb(0xa3, 0xa3, 0xa3),
                ink: rgb(0xf2, 0xf2, 0xf2),
                ink_fg: rgb(0x17, 0x17, 0x17),
                red: rgb(0xef, 0x44, 0x44),
            }
        } else {
            Pal {
                bg: rgb(0xff, 0xff, 0xff),
                side: rgb(0xf7, 0xf7, 0xf7),
                surface: rgb(0xf4, 0xf4, 0xf4),
                hover: rgb(0xec, 0xec, 0xec),
                line: rgb(0xe5, 0xe5, 0xe5),
                panel: rgb(0xff, 0xff, 0xff),
                fg: rgb(0x0d, 0x0d, 0x0d),
                muted: rgb(0x73, 0x73, 0x73),
                ink: rgb(0x0d, 0x0d, 0x0d),
                ink_fg: rgb(0xff, 0xff, 0xff),
                red: rgb(0xef, 0x44, 0x44),
            }
        }
    }
    /// The same colour with a different opacity.
    pub fn alpha(c: Color32, a: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
    }
}

/// Palette of the currently selected theme.
pub fn pal() -> Pal {
    Pal::new(!is_light())
}

pub fn is_light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

fn path() -> std::path::PathBuf {
    super::session::path().with_file_name("theme.txt")
}

/// Loads the persisted theme choice.
pub fn restore() {
    LIGHT.store(
        std::fs::read_to_string(path()).is_ok_and(|s| s.trim() == "light"),
        Ordering::Relaxed,
    );
}

/// View ▸ Appearance: Dark / Light switch, persisted next to the language file.
pub fn menu(ui: &mut egui::Ui) {
    ui.menu_button(super::tr("Appearance"), |ui| {
        for (label, light) in [(super::tr("Dark"), false), (super::tr("Light"), true)] {
            if ui.selectable_label(is_light() == light, label).clicked() {
                LIGHT.store(light, Ordering::Relaxed);
                apply(ui.ctx(), light);
                if let Some(parent) = path().parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(e) = std::fs::write(path(), if light { "light" } else { "dark" }) {
                    eprintln!("Theme: {e}");
                }
                ui.close_menu();
            }
        }
    });
}

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn font_m(size: f32) -> FontId {
    FontId::new(size, medium())
}
pub fn font_sb(size: f32) -> FontId {
    FontId::new(size, semibold())
}

/// Registers Inter (regular / medium / semibold). The default fonts stay behind
/// it as fallback, so symbols and emoji keep rendering.
fn install_fonts(ctx: &egui::Context) {
    let mut fd = FontDefinitions::default();
    let faces: [(&str, &'static [u8]); 3] = [
        (
            "Inter",
            include_bytes!("../../../assets/fonts/Inter-Regular.ttf"),
        ),
        (
            "InterMedium",
            include_bytes!("../../../assets/fonts/Inter-Medium.ttf"),
        ),
        (
            "InterSemiBold",
            include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"),
        ),
    ];
    for (name, bytes) in faces {
        fd.font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    let fallback = fd
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let with = |first: &str| {
        let mut v = vec![first.to_owned()];
        v.extend(fallback.iter().cloned());
        v
    };
    fd.families.insert(FontFamily::Proportional, with("Inter"));
    fd.families.insert(medium(), with("InterMedium"));
    fd.families.insert(semibold(), with("InterSemiBold"));
    // Monospace keeps its own face; Inter only backs it up for Turkish glyphs.
    fd.families
        .entry(FontFamily::Monospace)
        .or_default()
        .push("Inter".to_owned());
    ctx.set_fonts(fd);
}

/// Applies the Purna theme to an egui context.
pub fn apply(ctx: &egui::Context, light: bool) {
    egui_extras::install_image_loaders(ctx);
    let fonts_id = egui::Id::new("purna-fonts-installed");
    if !ctx.data(|d| d.get_temp::<bool>(fonts_id).unwrap_or(false)) {
        install_fonts(ctx);
        ctx.data_mut(|d| d.insert_temp(fonts_id, true));
    }
    let p = Pal::new(!light);
    let mut v = if light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.side;
    v.faint_bg_color = p.surface;
    v.code_bg_color = p.surface;
    v.window_stroke = Stroke::new(1.0_f32, p.line);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(12);
    v.selection.bg_fill = Pal::alpha(p.fg, if light { 36 } else { 56 });
    v.selection.stroke = Stroke::new(1.0_f32, p.fg);
    v.hyperlink_color = p.fg;
    v.error_fg_color = p.red;

    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
    v.widgets.noninteractive.bg_fill = p.bg;
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.fg_stroke = Stroke::new(1.0_f32, p.fg);
        w.corner_radius = CornerRadius::same(8);
        w.expansion = 0.0;
    }
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.bg_stroke = Stroke::NONE;
    }
    let pressed = Pal::alpha(p.fg, if light { 40 } else { 64 });
    v.widgets.inactive.bg_fill = p.surface;
    v.widgets.inactive.weak_bg_fill = p.surface;
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.active.bg_fill = pressed;
    v.widgets.active.weak_bg_fill = pressed;
    v.widgets.open.bg_fill = p.hover;
    v.widgets.open.weak_bg_fill = p.hover;
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 12],
        blur: 40,
        spread: 0,
        color: Color32::from_black_alpha(if light { 46 } else { 140 }),
    };
    v.popup_shadow = v.window_shadow;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.scroll = egui::style::ScrollStyle {
            bar_width: 6.0,
            floating: true,
            floating_width: 4.0,
            floating_allocated_width: 0.0,
            handle_min_length: 28.0,
            foreground_color: false,
            dormant_background_opacity: 0.0,
            active_background_opacity: 0.0,
            interact_background_opacity: 0.0,
            dormant_handle_opacity: 0.0,
            active_handle_opacity: 0.45,
            interact_handle_opacity: 0.7,
            ..egui::style::ScrollStyle::floating()
        };
        use egui::TextStyle::{Body, Button, Heading, Small};
        s.text_styles.insert(Body, font(13.0));
        s.text_styles.insert(Button, font_m(13.0));
        s.text_styles.insert(Small, font(11.0));
        s.text_styles.insert(Heading, font_sb(17.0));
    });
}

/// Dock chrome: flat tab strip, rounded tabs, hairline separators.
pub fn dock_style(base: &egui::Style) -> egui_dock::Style {
    let p = pal();
    let mut style = egui_dock::Style::from_egui(base);
    style.tab_bar.height = 28.;
    style.tab_bar.show_scroll_bar_on_overflow = false;
    style.tab_bar.bg_fill = p.side;
    style.tab_bar.hline_color = p.line;
    style.tab.tab_body.inner_margin = egui::Margin::same(2);
    style.tab.tab_body.bg_fill = p.bg;
    style.tab.tab_body.stroke = Stroke::NONE;
    style.separator.width = 1.;
    style.separator.color_idle = p.line;
    style.separator.color_hovered = p.muted;
    style.separator.color_dragged = p.fg;
    for (tab, text, fill) in [
        (&mut style.tab.active, p.fg, p.bg),
        (&mut style.tab.focused, p.fg, p.bg),
        (&mut style.tab.inactive, p.muted, Color32::TRANSPARENT),
        (&mut style.tab.hovered, p.fg, p.hover),
    ] {
        tab.bg_fill = fill;
        tab.text_color = text;
        tab.outline_color = Color32::TRANSPARENT;
        tab.corner_radius = CornerRadius::same(8);
    }
    style
}
