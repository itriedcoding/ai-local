//! Small themed building blocks: painted icons, icon buttons, pills.

use eframe::egui::{
    self, Color32, FontFamily, Pos2, Rect, Response, Rounding, Sense, Stroke, Ui, Vec2,
};

use crate::theme::{Theme, FAMILY_MEDIUM};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Plus,
    Search,
    Trash,
    Pencil,
    Copy,
    Send,
    Gear,
    Info,
    ChevronDown,
    Attach,
    Close,
    Check,
    Refresh,
    Folder,
    File,
    Up,
    Regenerate,
    Sidebar,
}

/// Painted line icon, sized to the icon button. Keeps the binary free of an
/// icon font and looks crisp at any DPI since everything is vector geometry.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, kind: Icon, color: Color32, width: f32) {
    let r = rect.shrink(rect.width() * 0.24);
    let stroke = Stroke::new(width, color);
    let p = |x: f32, y: f32| Pos2::new(r.left() + x * r.width(), r.top() + y * r.height());
    let w = r.width();
    match kind {
        Icon::Sidebar => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.0, 0.08), p(1.0, 0.92)),
                Rounding::same(2.0_f32),
                stroke,
            );
            painter.line_segment([p(0.36, 0.08), p(0.36, 0.92)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([p(0.5, 0.08), p(0.5, 0.92)], stroke);
            painter.line_segment([p(0.08, 0.5), p(0.92, 0.5)], stroke);
        }
        Icon::Close => {
            painter.line_segment([p(0.16, 0.16), p(0.84, 0.84)], stroke);
            painter.line_segment([p(0.84, 0.16), p(0.16, 0.84)], stroke);
        }
        Icon::Search => {
            painter.circle_stroke(p(0.42, 0.42), w * 0.3, stroke);
            painter.line_segment([p(0.64, 0.64), p(0.94, 0.94)], stroke);
        }
        Icon::Trash => {
            painter.line_segment([p(0.12, 0.2), p(0.88, 0.2)], stroke);
            painter.line_segment([p(0.38, 0.08), p(0.62, 0.08)], stroke);
            painter.line_segment([p(0.2, 0.24), p(0.28, 0.94)], stroke);
            painter.line_segment([p(0.8, 0.24), p(0.72, 0.94)], stroke);
            painter.line_segment([p(0.28, 0.94), p(0.72, 0.94)], stroke);
        }
        Icon::Pencil => {
            painter.line_segment([p(0.1, 0.9), p(0.3, 0.84)], stroke);
            painter.line_segment([p(0.1, 0.9), p(0.16, 0.7)], stroke);
            painter.line_segment([p(0.16, 0.7), p(0.74, 0.12)], stroke);
            painter.line_segment([p(0.74, 0.12), p(0.88, 0.26)], stroke);
            painter.line_segment([p(0.88, 0.26), p(0.3, 0.84)], stroke);
        }
        Icon::Copy => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.06, 0.22), p(0.68, 0.94)),
                Rounding::same(2.0_f32),
                stroke,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.32, 0.06), p(0.94, 0.72)),
                Rounding::same(2.0_f32),
                stroke,
            );
        }
        Icon::Send => {
            painter.line_segment([p(0.08, 0.5), p(0.92, 0.5)], stroke);
            painter.line_segment([p(0.58, 0.16), p(0.92, 0.5)], stroke);
            painter.line_segment([p(0.58, 0.84), p(0.92, 0.5)], stroke);
        }
        Icon::Gear => {
            painter.circle_stroke(p(0.5, 0.5), w * 0.24, stroke);
            for i in 0..6 {
                let angle = std::f32::consts::TAU * i as f32 / 6.0;
                let (s, c) = angle.sin_cos();
                painter.line_segment(
                    [
                        Pos2::new(p(0.5, 0.5).x + c * w * 0.32, p(0.5, 0.5).y + s * w * 0.32),
                        Pos2::new(p(0.5, 0.5).x + c * w * 0.46, p(0.5, 0.5).y + s * w * 0.46),
                    ],
                    stroke,
                );
            }
        }
        Icon::Info => {
            painter.circle_stroke(p(0.5, 0.5), w * 0.42, stroke);
            painter.circle_filled(p(0.5, 0.28), width * 0.62, color);
            painter.line_segment([p(0.5, 0.45), p(0.5, 0.74)], stroke);
        }
        Icon::ChevronDown => {
            painter.line_segment([p(0.18, 0.36), p(0.5, 0.66)], stroke);
            painter.line_segment([p(0.5, 0.66), p(0.82, 0.36)], stroke);
        }
        Icon::Attach => {
            painter.circle_stroke(p(0.4, 0.55), w * 0.26, stroke);
            painter.line_segment([p(0.5, 0.9), p(0.82, 0.55)], stroke);
            painter.line_segment([p(0.46, 0.62), p(0.9, 0.2)], stroke);
        }
        Icon::Check => {
            painter.line_segment([p(0.12, 0.55), p(0.4, 0.82)], stroke);
            painter.line_segment([p(0.4, 0.82), p(0.9, 0.22)], stroke);
        }
        Icon::Refresh => {
            painter.circle_stroke(p(0.5, 0.5), w * 0.36, stroke);
            painter.line_segment([p(0.66, 0.06), p(0.86, 0.3)], stroke);
            painter.line_segment([p(0.86, 0.3), p(0.6, 0.34)], stroke);
        }
        Icon::Folder => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.06, 0.2), p(0.94, 0.86)),
                Rounding::same(2.0_f32),
                stroke,
            );
            painter.line_segment([p(0.06, 0.36), p(0.94, 0.36)], stroke);
        }
        Icon::File => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.18, 0.06), p(0.82, 0.94)),
                Rounding::same(2.0_f32),
                stroke,
            );
            for i in 0..3 {
                let y = 0.42 + i as f32 * 0.16;
                painter.line_segment([p(0.32, y), p(0.68, y)], stroke);
            }
        }
        Icon::Up => {
            painter.line_segment([p(0.5, 0.88), p(0.5, 0.14)], stroke);
            painter.line_segment([p(0.2, 0.44), p(0.5, 0.14)], stroke);
            painter.line_segment([p(0.8, 0.44), p(0.5, 0.14)], stroke);
        }
        Icon::Regenerate => {
            painter.circle_stroke(p(0.5, 0.5), w * 0.36, stroke);
            painter.line_segment([p(0.7, 0.6), p(0.86, 0.34)], stroke);
            painter.line_segment([p(0.86, 0.34), p(0.58, 0.28)], stroke);
        }
    }
}

pub fn icon_button(ui: &mut Ui, kind: Icon, theme: &Theme, tooltip: &str) -> Response {
    icon_button_sized(ui, kind, theme, tooltip, 30.0)
}

pub fn icon_button_sized(
    ui: &mut Ui,
    kind: Icon,
    theme: &Theme,
    tooltip: &str,
    size: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = response.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(7.0_f32), theme.palette.hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if response.enabled() {
        if hovered {
            theme.palette.text
        } else {
            theme.palette.muted
        }
    } else {
        theme.palette.faint
    };
    paint_icon(ui.painter(), rect, kind, color, 1.5);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// Filled primary button (white in dark mode, black in light mode).
pub fn primary_button(ui: &mut Ui, label: &str, theme: &Theme, enabled: bool) -> Response {
    let text = egui::RichText::new(label)
        .size(theme.sizes.small)
        .family(FontFamily::Name(FAMILY_MEDIUM.into()))
        .color(if enabled {
            theme.palette.on_accent
        } else {
            theme.palette.faint
        });
    let fill = if enabled {
        theme.palette.accent
    } else {
        theme.palette.elevated
    };
    let response = ui.add_enabled(
        enabled,
        egui::Button::new(text)
            .fill(fill)
            .rounding(Rounding::same(8.0_f32))
            .min_size(egui::vec2(0.0, 30.0)),
    );
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Quiet button used for secondary actions.
pub fn ghost_button(ui: &mut Ui, label: &str, theme: &Theme) -> Response {
    let text = egui::RichText::new(label)
        .size(theme.sizes.small)
        .color(theme.palette.muted);
    let response = ui.add(egui::Button::new(text).frame(false));
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn pill(ui: &mut Ui, text: &str, theme: &Theme) -> Response {
    let label = egui::RichText::new(text)
        .size(theme.sizes.tiny)
        .color(theme.palette.muted)
        .family(FontFamily::Name(FAMILY_MEDIUM.into()));
    egui::Frame::none()
        .fill(theme.palette.elevated)
        .stroke(Stroke::new(1.0_f32, theme.palette.border))
        .rounding(Rounding::same(999.0_f32))
        .inner_margin(egui::Margin::symmetric(8.0_f32, 2.0_f32))
        .show(ui, |ui| ui.label(label))
        .response
}

pub fn hairline(ui: &mut Ui, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 1.0),
        Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, Rounding::ZERO, theme.palette.border);
}

/// Section heading used across settings and about.
pub fn section_title(ui: &mut Ui, text: &str, theme: &Theme) {
    ui.label(
        egui::RichText::new(text)
            .size(theme.sizes.small)
            .color(theme.palette.muted)
            .family(FontFamily::Name(FAMILY_MEDIUM.into())),
    );
    ui.add_space(6.0);
}

pub fn warn(ui: &mut Ui, text: &str, theme: &Theme, danger: bool) {
    ui.label(
        egui::RichText::new(text)
            .size(theme.sizes.small)
            .color(if danger {
                theme.palette.danger
            } else {
                theme.palette.warning
            }),
    );
}
