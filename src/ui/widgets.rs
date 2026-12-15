//! Reusable styled widgets painted directly with egui.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2,
};

use super::theme::*;

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

pub fn glass_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(Color32::from_rgb(13, 21, 18))
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(14, 11))
}

pub fn modal_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(22))
        .shadow(egui::epaint::Shadow {
            offset: [0, 18],
            blur: 44,
            spread: 0,
            color: Color32::from_black_alpha(150),
        })
}

fn paint_icon(
    painter: &egui::Painter,
    icon: &egui::TextureHandle,
    center: Pos2,
    size: f32,
    tint: Color32,
) {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    painter.image(
        icon.id(),
        rect,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        tint,
    );
}

pub fn icon_button(
    ui: &mut Ui,
    icon: &egui::TextureHandle,
    tooltip: &str,
    selected: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(32.0, 30.0), Sense::click());
    let response = response.on_hover_text(tooltip);
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let bg = if selected {
            Some(ACCENT_STRONG)
        } else if response.is_pointer_button_down_on() {
            Some(SURFACE_3)
        } else if hovered {
            Some(SURFACE_2)
        } else {
            None
        };
        if let Some(bg) = bg {
            ui.painter().rect_filled(rect, CornerRadius::same(9), bg);
        }
        let tint = if selected || hovered {
            ON_ACCENT
        } else {
            Color32::from_rgb(188, 208, 198)
        };
        paint_icon(ui.painter(), icon, rect.center(), 18.0, tint);
    }
    response
}

pub fn primary_icon_button(ui: &mut Ui, icon: &egui::TextureHandle, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(38.0, 34.0), Sense::click());
    let response = response.on_hover_text(tooltip);
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let pressed = response.is_pointer_button_down_on();
        let center = rect.center();
        let radius = if hovered { 17.0 } else { 16.0 };
        if hovered {
            ui.painter().circle_filled(
                center,
                radius + 4.0,
                Color32::from_rgba_unmultiplied(74, 222, 128, 48),
            );
        }
        let fill = if pressed {
            Color32::from_rgb(9, 106, 67)
        } else if hovered {
            Color32::from_rgb(18, 150, 96)
        } else {
            ACCENT_STRONG
        };
        ui.painter().circle_filled(center, radius, fill);
        paint_icon(ui.painter(), icon, center, 17.0, ON_ACCENT);
    }
    response
}

pub fn styled_button(
    ui: &mut Ui,
    label: &str,
    icon: Option<&egui::TextureHandle>,
    primary: bool,
    min_width: f32,
) -> Response {
    let font = body_font(13.5);
    let text_color = if primary { ON_ACCENT } else { TEXT };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, text_color);
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let gap = if icon.is_some() { 7.0 } else { 0.0 };
    let width = (galley.size().x + icon_w + gap + 32.0).max(min_width);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 36.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let pressed = response.is_pointer_button_down_on();
        let (fill, stroke) = if primary {
            let fill = if pressed {
                Color32::from_rgb(9, 104, 66)
            } else if hovered {
                Color32::from_rgb(17, 148, 96)
            } else {
                ACCENT_STRONG
            };
            (fill, Stroke::new(1.0, lerp_color(ACCENT, ON_ACCENT, 0.35)))
        } else {
            let fill = if pressed || hovered {
                SURFACE_3
            } else {
                SURFACE_2
            };
            let stroke = if hovered {
                Stroke::new(1.0, ACCENT)
            } else {
                Stroke::new(1.0, BORDER)
            };
            (fill, stroke)
        };
        ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(10),
            stroke,
            egui::StrokeKind::Inside,
        );
        let content_w = icon_w + gap + galley.size().x;
        let mut x = rect.center().x - content_w / 2.0;
        if let Some(icon) = icon {
            paint_icon(
                ui.painter(),
                icon,
                Pos2::new(x + icon_w / 2.0, rect.center().y),
                16.0,
                text_color,
            );
            x += icon_w + gap;
        }
        ui.painter().galley(
            Pos2::new(x, rect.center().y - galley.size().y / 2.0),
            galley,
            text_color,
        );
    }
    response
}

pub fn primary_button(ui: &mut Ui, label: &str, icon: Option<&egui::TextureHandle>) -> Response {
    styled_button(ui, label, icon, true, 0.0)
}

pub fn secondary_button(ui: &mut Ui, label: &str, icon: Option<&egui::TextureHandle>) -> Response {
    styled_button(ui, label, icon, false, 0.0)
}

pub fn chip_button(
    ui: &mut Ui,
    label: &str,
    icon: Option<&egui::TextureHandle>,
    selected: bool,
) -> Response {
    let color = if selected { ACCENT_LIGHT } else { TEXT_DIM };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), body_font(12.5), color);
    let icon_w = if icon.is_some() { 15.0 } else { 0.0 };
    let gap = if icon.is_some() { 5.0 } else { 0.0 };
    let width = galley.size().x + icon_w + gap + 20.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 28.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let fill = if selected {
            ACCENT_TINT
        } else if hovered {
            SURFACE_3
        } else {
            SURFACE_2
        };
        let stroke = if selected || hovered {
            Stroke::new(1.0, ACCENT)
        } else {
            Stroke::new(1.0, BORDER)
        };
        ui.painter().rect_filled(rect, CornerRadius::same(14), fill);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(14),
            stroke,
            egui::StrokeKind::Inside,
        );
        let content_w = icon_w + gap + galley.size().x;
        let mut x = rect.center().x - content_w / 2.0;
        if let Some(icon) = icon {
            paint_icon(
                ui.painter(),
                icon,
                Pos2::new(x + icon_w / 2.0, rect.center().y),
                15.0,
                color,
            );
            x += icon_w + gap;
        }
        ui.painter().galley(
            Pos2::new(x, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    }
    response
}

fn ev(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

pub fn toggle_row(ui: &mut Ui, title: &str, subtitle: &str, value: &mut bool) -> bool {
    // Leave a strip on the right for the floating scrollbar so clicking the
    // scrollbar does not accidentally toggle the setting.
    let width = (ui.available_width() - 8.0).max(120.0);
    let height = if subtitle.is_empty() { 32.0 } else { 44.0 };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let mut changed = false;
    if response.clicked() {
        *value = !*value;
        changed = true;
    }
    let switch_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 44.0, rect.center().y - 12.0),
        egui::vec2(42.0, 24.0),
    );
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("toggle"), *value, 0.14);
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter().rect_filled(
                rect.expand2(egui::vec2(4.0, 1.0)),
                CornerRadius::same(10),
                SURFACE_2,
            );
        }
        let title_pos = if subtitle.is_empty() {
            Pos2::new(rect.left() + 6.0, rect.center().y)
        } else {
            Pos2::new(rect.left() + 6.0, rect.top() + 12.0)
        };
        ui.painter()
            .text(title_pos, Align2::LEFT_CENTER, title, body_font(13.0), TEXT);
        if !subtitle.is_empty() {
            ui.painter().text(
                Pos2::new(rect.left() + 6.0, rect.top() + 29.0),
                Align2::LEFT_CENTER,
                subtitle,
                body_font(11.0),
                TEXT_FAINT,
            );
        }
        let fill = lerp_color(SURFACE_3, ACCENT_STRONG, t);
        let stroke = if response.hovered() {
            Stroke::new(1.0, ACCENT_LIGHT)
        } else {
            Stroke::new(1.0, lerp_color(BORDER, ACCENT, t))
        };
        ui.painter()
            .rect_filled(switch_rect, CornerRadius::same(12), fill);
        ui.painter().rect_stroke(
            switch_rect,
            CornerRadius::same(12),
            stroke,
            egui::StrokeKind::Inside,
        );
        let cx = ev(switch_rect.left() + 12.0, switch_rect.right() - 12.0, t);
        let center = Pos2::new(cx, switch_rect.center().y);
        ui.painter().circle_filled(
            center + egui::vec2(0.0, 1.0),
            8.5,
            Color32::from_black_alpha(70),
        );
        ui.painter().circle_filled(center, 8.0, ON_ACCENT);
    }
    changed
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), body_font(11.0), color);
    let size = egui::vec2(galley.size().x + 16.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
        ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(11),
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 80),
            ),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            Pos2::new(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            color,
        );
    }
    response
}

pub fn key_cap(ui: &mut Ui, text: &str, width: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 24.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), SURFACE_2);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(7),
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            mono_font(11.5),
            TEXT,
        );
    }
    response
}

pub fn seek_bar(ui: &mut Ui, position: f64, duration: f64) -> (Response, Option<f64>) {
    let width = ui.available_width().max(120.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 24.0), Sense::click_and_drag());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let duration = duration.max(0.0);
    let mut new_value = None;
    let mut ratio = if duration > 0.0 {
        (position / duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    if duration > 0.0
        && (response.dragged() || response.drag_started() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let x0 = rect.left() + 7.0;
        let x1 = rect.right() - 7.0;
        ratio = ((pos.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
        new_value = Some(ratio as f64 * duration);
    }

    if ui.is_rect_visible(rect) {
        let x0 = rect.left() + 7.0;
        let x1 = rect.right() - 7.0;
        let cy = rect.center().y;
        let track = Rect::from_min_max(Pos2::new(x0, cy - 2.0), Pos2::new(x1, cy + 2.0));
        let track_fill = if duration > 0.0 {
            SURFACE_2
        } else {
            Color32::from_rgb(19, 30, 26)
        };
        ui.painter()
            .rect_filled(track, CornerRadius::same(2), track_fill);
        let filled_x = x0 + (x1 - x0) * ratio;
        if filled_x > x0 + 0.5 {
            let filled = Rect::from_min_max(Pos2::new(x0, cy - 2.0), Pos2::new(filled_x, cy + 2.0));
            ui.painter()
                .rect_filled(filled, CornerRadius::same(2), ACCENT);
        }
        let active = response.hovered() || response.dragged();
        let thumb_x = filled_x.clamp(x0, x1);
        let radius = if response.dragged() {
            7.0
        } else if active {
            6.0
        } else {
            4.5
        };
        if active {
            ui.painter().circle_filled(
                Pos2::new(thumb_x, cy),
                radius + 5.0,
                Color32::from_rgba_unmultiplied(74, 222, 128, 42),
            );
        }
        ui.painter()
            .circle_filled(Pos2::new(thumb_x, cy), radius, ON_ACCENT);
        if active {
            ui.painter()
                .circle_stroke(Pos2::new(thumb_x, cy), radius, Stroke::new(1.5, ACCENT));
        }
    }
    (response, new_value)
}

pub fn volume_slider(ui: &mut Ui, value: &mut f32, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 24.0), Sense::click_and_drag());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let old = *value;
    if (response.dragged() || response.drag_started() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let x0 = rect.left() + 6.0;
        let x1 = rect.right() - 6.0;
        *value = ((pos.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
    }
    if ui.is_rect_visible(rect) {
        let x0 = rect.left() + 6.0;
        let x1 = rect.right() - 6.0;
        let cy = rect.center().y;
        let track = Rect::from_min_max(Pos2::new(x0, cy - 2.0), Pos2::new(x1, cy + 2.0));
        ui.painter()
            .rect_filled(track, CornerRadius::same(2), SURFACE_2);
        let filled_x = x0 + (x1 - x0) * value.clamp(0.0, 1.0);
        if filled_x > x0 + 0.5 {
            let filled = Rect::from_min_max(Pos2::new(x0, cy - 2.0), Pos2::new(filled_x, cy + 2.0));
            ui.painter()
                .rect_filled(filled, CornerRadius::same(2), ACCENT);
        }
        let active = response.hovered() || response.dragged();
        let radius = if active { 5.5 } else { 4.0 };
        if active {
            ui.painter().circle_filled(
                Pos2::new(filled_x, cy),
                radius + 4.0,
                Color32::from_rgba_unmultiplied(74, 222, 128, 42),
            );
        }
        ui.painter()
            .circle_filled(Pos2::new(filled_x, cy), radius, ON_ACCENT);
        if active {
            ui.painter()
                .circle_stroke(Pos2::new(filled_x, cy), radius, Stroke::new(1.5, ACCENT));
        }
    }
    (old - *value).abs() > f32::EPSILON
}
