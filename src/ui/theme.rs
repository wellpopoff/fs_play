//! Visual theme for fs_play: palette, typography and egui widget styles.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke};

pub const HEADING_FAMILY: &str = "heading";

pub const BG: Color32 = Color32::from_rgb(8, 13, 11);
pub const BG_DEEP: Color32 = Color32::from_rgb(5, 8, 7);
pub const SURFACE: Color32 = Color32::from_rgb(15, 24, 20);
pub const SURFACE_2: Color32 = Color32::from_rgb(21, 33, 28);
pub const SURFACE_3: Color32 = Color32::from_rgb(29, 45, 38);
pub const BORDER: Color32 = Color32::from_rgb(39, 59, 50);
pub const TEXT: Color32 = Color32::from_rgb(232, 242, 237);
pub const TEXT_DIM: Color32 = Color32::from_rgb(143, 166, 155);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(94, 117, 106);
pub const ACCENT: Color32 = Color32::from_rgb(74, 222, 128);
pub const ACCENT_LIGHT: Color32 = Color32::from_rgb(167, 243, 208);
pub const ACCENT_STRONG: Color32 = Color32::from_rgb(12, 127, 80);
pub const ACCENT_TINT: Color32 = Color32::from_rgb(18, 62, 45);
pub const SUCCESS: Color32 = Color32::from_rgb(110, 231, 183);
pub const DANGER: Color32 = Color32::from_rgb(255, 107, 107);
pub const ON_ACCENT: Color32 = Color32::from_rgb(244, 253, 248);

pub fn heading_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(HEADING_FAMILY.into()))
}

pub fn body_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn mono_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn windows_fonts_dir() -> PathBuf {
    std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts")
}

fn load_font(fonts: &mut egui::FontDefinitions, key: &str, path: &std::path::Path) -> bool {
    match std::fs::read(path) {
        Ok(bytes) => {
            fonts
                .font_data
                .insert(key.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            true
        }
        Err(err) => {
            log::debug!("cannot load font {}: {err}", path.display());
            false
        }
    }
}

fn install_fonts(ctx: &egui::Context) {
    let dir = windows_fonts_dir();
    let mut fonts = egui::FontDefinitions::default();
    let mut proportional = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut heading = proportional.clone();
    let mut mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    if load_font(&mut fonts, "Segoe-UI", &dir.join("segoeui.ttf")) {
        proportional.insert(0, "Segoe-UI".to_owned());
    }
    if load_font(&mut fonts, "Segoe-UI-Semibold", &dir.join("seguisb.ttf")) {
        heading.insert(0, "Segoe-UI-Semibold".to_owned());
    } else if fonts.font_data.contains_key("Segoe-UI") {
        heading.insert(0, "Segoe-UI".to_owned());
    }
    if load_font(&mut fonts, "Consolas", &dir.join("consola.ttf")) {
        mono.insert(0, "Consolas".to_owned());
    }

    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts
        .families
        .insert(FontFamily::Name(HEADING_FAMILY.into()), heading);
    fonts.families.insert(FontFamily::Monospace, mono);
    ctx.set_fonts(fonts);
}

pub fn configure(ctx: &egui::Context) {
    install_fonts(ctx);

    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(18);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 16],
        blur: 40,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 26,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    visuals.selection.bg_fill = ACCENT_STRONG;
    visuals.selection.stroke = Stroke::new(1.0, ON_ACCENT);
    visuals.hyperlink_color = ACCENT_LIGHT;
    visuals.faint_bg_color = SURFACE;
    visuals.extreme_bg_color = BG_DEEP;
    visuals.text_edit_bg_color = Some(BG_DEEP);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = SURFACE;
    widgets.noninteractive.weak_bg_fill = SURFACE;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    widgets.noninteractive.corner_radius = CornerRadius::same(10);

    widgets.inactive.bg_fill = SURFACE_2;
    widgets.inactive.weak_bg_fill = SURFACE_2;
    widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    widgets.inactive.corner_radius = CornerRadius::same(10);

    widgets.hovered.bg_fill = SURFACE_3;
    widgets.hovered.weak_bg_fill = SURFACE_3;
    widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    widgets.hovered.fg_stroke = Stroke::new(1.0, ON_ACCENT);
    widgets.hovered.corner_radius = CornerRadius::same(10);
    widgets.hovered.expansion = 0.0;

    widgets.active.bg_fill = ACCENT_STRONG;
    widgets.active.weak_bg_fill = ACCENT_STRONG;
    widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    widgets.active.fg_stroke = Stroke::new(1.0, ON_ACCENT);
    widgets.active.corner_radius = CornerRadius::same(10);

    widgets.open.bg_fill = SURFACE_3;
    widgets.open.weak_bg_fill = SURFACE_3;
    widgets.open.bg_stroke = Stroke::new(1.0, ACCENT);
    widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    widgets.open.corner_radius = CornerRadius::same(10);

    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size = egui::vec2(40.0, 30.0);
        style.spacing.window_margin = egui::Margin::same(0);
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = true;
        style
            .text_styles
            .insert(egui::TextStyle::Heading, heading_font(22.0));
        style
            .text_styles
            .insert(egui::TextStyle::Body, body_font(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, body_font(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Small, body_font(11.5));
        style
            .text_styles
            .insert(egui::TextStyle::Monospace, mono_font(13.0));
    });
}
