//! Purna visual identity, built on the Sentez design language (v2).
//!
//! * A strict black-and-white palette with a dark and a light variant. Colour is
//!   reserved for meaning (warnings, errors, class icons).
//! * Floating cards: every dock panel is a rounded card resting on a darker
//!   `canvas`, separated by an 8 px gutter. No heavy borders anywhere.
//! * Inter typography in four faces (regular, medium, semibold, italic).
//! * Generous corner radii: 10 px controls, 12 px menus, 14 px cards, 16 px windows.
//! * Soft motion: every hover / selection / toggle eases over ~140 ms.
//!
//! Every colour in the editor chrome comes from [`Pal`]; widgets never hard-code
//! their own greys, so switching theme restyles the whole application. The
//! reusable widgets that sit on top of this theme live in [`super::kit`].

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, Visuals,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

static LIGHT: AtomicBool = AtomicBool::new(false);

/// Corner radius of buttons, inputs and rows.
pub const R_CONTROL: u8 = 10;
/// Corner radius of menus and popups.
pub const R_MENU: u8 = 12;
/// Corner radius of windows and modals.
pub const R_CARD: u8 = 16;
/// Corner radius of the floating dock panels.
pub const R_PANEL: u8 = 14;
/// Gutter between dock panels and around the dock area.
pub const GUTTER: i8 = 6;

/// Semantic colour palette. Fields are named after their role, not their value.
#[derive(Clone, Copy)]
pub struct Pal {
    /// Window canvas: the surface the floating cards rest on, plus the chrome bars.
    pub canvas: Color32,
    /// Docked panel (card) / window background.
    pub bg: Color32,
    /// Recessed surface: text inputs and the code well.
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
    /// Warning colour.
    pub warn: Color32,
    /// Success colour.
    pub ok: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Pal {
    pub const fn new(dark: bool) -> Pal {
        if dark {
            Pal {
                canvas: rgb(0x11, 0x11, 0x11),
                bg: rgb(0x1d, 0x1d, 0x1d),
                side: rgb(0x15, 0x15, 0x15),
                surface: rgb(0x27, 0x27, 0x27),
                hover: rgb(0x31, 0x31, 0x31),
                line: rgb(0x2f, 0x2f, 0x2f),
                panel: rgb(0x25, 0x25, 0x25),
                fg: rgb(0xf2, 0xf2, 0xf2),
                muted: rgb(0xa3, 0xa3, 0xa3),
                ink: rgb(0xf2, 0xf2, 0xf2),
                ink_fg: rgb(0x17, 0x17, 0x17),
                red: rgb(0xef, 0x44, 0x44),
                warn: rgb(0xf5, 0xb2, 0x3c),
                ok: rgb(0x4a, 0xde, 0x80),
            }
        } else {
            Pal {
                canvas: rgb(0xec, 0xec, 0xec),
                bg: rgb(0xff, 0xff, 0xff),
                side: rgb(0xf5, 0xf5, 0xf5),
                surface: rgb(0xf3, 0xf3, 0xf3),
                hover: rgb(0xe9, 0xe9, 0xe9),
                line: rgb(0xe2, 0xe2, 0xe2),
                panel: rgb(0xff, 0xff, 0xff),
                fg: rgb(0x0d, 0x0d, 0x0d),
                muted: rgb(0x73, 0x73, 0x73),
                ink: rgb(0x0d, 0x0d, 0x0d),
                ink_fg: rgb(0xff, 0xff, 0xff),
                red: rgb(0xdc, 0x26, 0x26),
                warn: rgb(0xb4, 0x6a, 0x00),
                ok: rgb(0x16, 0x8a, 0x45),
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

/// Switches theme, restyles the context and persists the choice next to the
/// language file.
pub fn set_light(ctx: &egui::Context, light: bool) {
    LIGHT.store(light, Ordering::Relaxed);
    apply(ctx, light);
    if let Some(parent) = path().parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(e) = std::fs::write(path(), if light { "light" } else { "dark" }) {
        eprintln!("Theme: {e}");
    }
}

/// View ▸ Appearance: Dark / Light switch.
pub fn menu(ui: &mut egui::Ui) {
    ui.menu_button(super::tr("Appearance"), |ui| {
        for (label, light) in [(super::tr("Dark"), false), (super::tr("Light"), true)] {
            if ui.selectable_label(is_light() == light, label).clicked() {
                set_light(ui.ctx(), light);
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
pub fn italic() -> FontFamily {
    FontFamily::Name("italic".into())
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
pub fn font_i(size: f32) -> FontId {
    FontId::new(size, italic())
}
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Registers Inter (regular / medium / semibold / italic). The default fonts
/// stay behind it as fallback, so symbols and emoji keep rendering.
fn install_fonts(ctx: &egui::Context) {
    let mut fd = FontDefinitions::default();
    let faces: [(&str, &'static [u8]); 4] = [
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
        (
            "InterItalic",
            include_bytes!("../../../assets/fonts/Inter-Italic.ttf"),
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
    fd.families.insert(italic(), with("InterItalic"));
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
    v.panel_fill = p.canvas;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.side;
    v.faint_bg_color = Pal::alpha(p.fg, if light { 7 } else { 8 });
    v.code_bg_color = p.surface;
    v.window_stroke = Stroke::new(1.0_f32, p.line);
    v.window_corner_radius = CornerRadius::same(R_CARD);
    v.menu_corner_radius = CornerRadius::same(R_MENU);
    v.selection.bg_fill = Pal::alpha(p.fg, if light { 34 } else { 56 });
    v.selection.stroke = Stroke::new(1.0_f32, p.fg);
    v.hyperlink_color = p.fg;
    v.error_fg_color = p.red;
    v.warn_fg_color = p.warn;
    v.text_cursor.stroke = Stroke::new(2.0_f32, p.fg);
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    v.striped = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.slider_trailing_fill = true;
    v.indent_has_left_vline = false;
    v.window_highlight_topmost = false;

    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
    v.widgets.noninteractive.bg_fill = p.bg;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.fg);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(R_CONTROL);
        w.expansion = 0.0;
    }
    let hover_line = Pal::alpha(p.fg, if light { 70 } else { 90 });
    let press_line = Pal::alpha(p.fg, if light { 130 } else { 150 });
    let pressed = Pal::alpha(p.fg, if light { 40 } else { 64 });
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.fg);
    v.widgets.inactive.bg_fill = p.surface;
    v.widgets.inactive.weak_bg_fill = p.surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.line);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.fg);
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, hover_line);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.fg);
    v.widgets.active.bg_fill = pressed;
    v.widgets.active.weak_bg_fill = pressed;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, press_line);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.fg);
    v.widgets.open.bg_fill = p.hover;
    v.widgets.open.weak_bg_fill = p.hover;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, hover_line);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 12],
        blur: 40,
        spread: 0,
        color: Color32::from_black_alpha(if light { 46 } else { 140 }),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if light { 40 } else { 120 }),
    };
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size = egui::vec2(34.0, 26.0);
        s.spacing.menu_margin = Margin::same(6);
        s.spacing.window_margin = Margin::same(16);
        s.spacing.indent = 14.0;
        s.spacing.icon_width = 16.0;
        s.spacing.icon_width_inner = 8.0;
        s.spacing.icon_spacing = 7.0;
        s.spacing.combo_width = 96.0;
        s.spacing.menu_spacing = 2.0;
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
        s.animation_time = 0.14;
        use egui::TextStyle::{Body, Button, Heading, Monospace, Small};
        s.text_styles.insert(Body, font(13.0));
        s.text_styles.insert(Button, font_m(13.0));
        s.text_styles.insert(Small, font(11.5));
        s.text_styles.insert(Monospace, mono(12.5));
        s.text_styles.insert(Heading, font_sb(17.0));
    });
}

/// Dock chrome: every leaf is a floating rounded card (tab strip on top, body
/// below) resting on the canvas. Gutters between cards double as resize handles
/// and only show a line while hovered or dragged.
pub fn dock_style(base: &egui::Style) -> egui_dock::Style {
    let p = pal();
    let mut style = egui_dock::Style::from_egui(base);
    let top = CornerRadius {
        nw: R_PANEL,
        ne: R_PANEL,
        sw: 0,
        se: 0,
    };
    let bottom = CornerRadius {
        nw: 0,
        ne: 0,
        sw: R_PANEL,
        se: R_PANEL,
    };
    style.dock_area_padding = Some(Margin::same(GUTTER));
    style.main_surface_border_stroke = Stroke::NONE;
    style.main_surface_border_rounding = CornerRadius::ZERO;
    style.tab_bar.height = 34.;
    style.tab_bar.show_scroll_bar_on_overflow = false;
    style.tab_bar.bg_fill = p.bg;
    style.tab_bar.hline_color = p.line;
    style.tab_bar.corner_radius = top;
    style.tab.hline_below_active_tab_name = false;
    style.tab.minimum_width = Some(56.);
    style.tab.tab_body.inner_margin = Margin::same(8);
    style.tab.tab_body.bg_fill = p.bg;
    style.tab.tab_body.stroke = Stroke::NONE;
    style.tab.tab_body.corner_radius = bottom;
    style.separator.width = (GUTTER as f32) * 2.;
    style.separator.extra_interact_width = 2.;
    style.separator.color_idle = Color32::TRANSPARENT;
    style.separator.color_hovered = Pal::alpha(p.fg, 60);
    style.separator.color_dragged = Pal::alpha(p.fg, 120);
    style.buttons.close_tab_color = p.muted;
    style.buttons.close_tab_active_color = p.fg;
    style.buttons.add_tab_color = p.muted;
    style.buttons.add_tab_active_color = p.fg;
    style.buttons.add_tab_bg_fill = Color32::TRANSPARENT;
    style.buttons.add_tab_border_color = Color32::TRANSPARENT;
    style.buttons.close_tab_bg_fill = p.hover;
    style.overlay.selection_color = Pal::alpha(p.fg, 36);
    // Tabs are soft pills inside the strip: the active one gets a plate.
    let pill = CornerRadius::same(R_CONTROL);
    for (tab, text, fill) in [
        (&mut style.tab.active, p.fg, p.surface),
        (&mut style.tab.focused, p.fg, p.surface),
        (&mut style.tab.inactive, p.muted, Color32::TRANSPARENT),
        (&mut style.tab.hovered, p.fg, p.hover),
        (&mut style.tab.active_with_kb_focus, p.fg, p.surface),
        (&mut style.tab.focused_with_kb_focus, p.fg, p.surface),
        (
            &mut style.tab.inactive_with_kb_focus,
            p.muted,
            Color32::TRANSPARENT,
        ),
    ] {
        tab.bg_fill = fill;
        tab.text_color = text;
        tab.outline_color = Color32::TRANSPARENT;
        tab.corner_radius = pill;
    }
    style
}
#[cfg(test)]
pub fn restore_for_test(light: bool) {
    LIGHT.store(light, Ordering::Relaxed)
}
