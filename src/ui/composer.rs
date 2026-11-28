//! Message composer: multi-line input, attachments, send/stop and drag & drop.

use eframe::egui::{
    self, Align, FontFamily, Key, Layout, Margin, Modifiers, RichText, Rounding, Stroke,
};

use super::widgets::{icon_button, paint_icon, Icon};
use super::{Action, ToastKind};
use crate::app::App;
use crate::files;
use crate::theme::{FAMILY_MEDIUM, CONTENT_MAX_WIDTH};

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let palette = app.theme.palette;
    let full = ui.available_width();
    let width = CONTENT_MAX_WIDTH.min((full - 48.0).max(320.0));
    let pad = ((full - width) * 0.5).max(10.0);

    // Dropped files attach directly.
    let dropped: Vec<std::path::PathBuf> = ui
        .ctx()
        .input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    for path in dropped {
        app.actions.push(Action::AttachFile(path));
    }

    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.vertical(|ui| {
            ui.set_width(width);

            if !app.view.attachments.is_empty() {
                attachments_row(app, ui);
                ui.add_space(4.0);
            }

            egui::Frame::none()
                .fill(palette.panel)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .rounding(Rounding::same(14.0_f32))
                .inner_margin(Margin::symmetric(12.0_f32, 8.0_f32))
                .show(ui, |ui| {
                    ui.set_width(width - 26.0);
                    input_field(app, ui);
                    ui.add_space(2.0);
                    toolbar(app, ui);
                });
        });
    });
}

fn input_field(app: &mut App, ui: &mut egui::Ui) {
    let sizes = app.theme.sizes;
    let palette = app.theme.palette;
    let id = egui::Id::new("composer-input");
    let had_focus = ui.memory(|memory| memory.has_focus(id));

    let mut submit = false;
    if had_focus && app.settings.send_on_enter {
        let enter = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
        if enter {
            // Consume the press so the text edit does not insert a newline.
            let _ = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            if !app.view.composer.trim().is_empty() {
                submit = true;
            }
        }
    }

    let hint = if app.view.is_streaming() {
        "Generating… press Stop to cancel"
    } else {
        "Send a message"
    };
    let response = ui.add(
        egui::TextEdit::multiline(&mut app.view.composer)
            .id(id)
            .desired_width(ui.available_width())
            .desired_rows(2)
            .frame(false)
            .return_key(None)
            .hint_text(RichText::new(hint).size(sizes.base).color(palette.faint))
            .font(egui::FontId::proportional(sizes.base))
            .text_color(palette.text),
    );

    if app.view.focus_composer {
        response.request_focus();
        app.view.focus_composer = false;
    }
    // Drag & drop anywhere over the composer.
    if response.hovered() || had_focus {
        let dropped: Vec<std::path::PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for path in dropped {
            app.actions.push(Action::AttachFile(path));
        }
    }

    if submit {
        app.actions.push(Action::Send);
    }
}

fn toolbar(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    ui.horizontal(|ui| {
        if icon_button(ui, Icon::Attach, &app.theme, "Attach a file from this PC").clicked() {
            app.actions.push(Action::OpenFileBrowser);
        }
        ui.label(
            RichText::new("files")
                .size(sizes.tiny)
                .color(palette.faint),
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if app.view.is_streaming() {
                let response = ui.add(
                    egui::Button::new(
                        RichText::new("Stop")
                            .size(sizes.small)
                            .color(palette.text)
                            .family(FontFamily::Name(FAMILY_MEDIUM.into())),
                    )
                    .fill(palette.elevated)
                    .stroke(Stroke::new(1.0_f32, palette.strong_border))
                    .rounding(Rounding::same(8.0_f32))
                    .min_size(egui::vec2(74.0, 30.0)),
                );
                if response.clicked() {
                    app.actions.push(Action::Stop);
                }
            } else {
                let ready = !app.view.composer.trim().is_empty() && app.api.has_key();
                let fill = if ready { palette.accent } else { palette.elevated };
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(38.0, 30.0), egui::Sense::click());
                ui.painter().rect_filled(rect, Rounding::same(8.0_f32), fill);
                paint_icon(
                    ui.painter(),
                    rect,
                    Icon::Send,
                    if ready { palette.on_accent } else { palette.faint },
                    1.6,
                );
                if response.clicked() && ready {
                    app.actions.push(Action::Send);
                }
                if response.hovered() && ready {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                response.on_hover_text(if app.api.has_key() {
                    "Send (Enter)"
                } else {
                    "Add an API key in Settings first"
                });
            }

            ui.add_space(6.0);
            let hint = if app.settings.send_on_enter {
                "Enter sends · Shift+Enter adds a line"
            } else {
                "Ctrl+Enter sends"
            };
            ui.label(RichText::new(hint).size(sizes.tiny).color(palette.faint));
        });
    });
}

fn attachments_row(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    let mut remove: Option<usize> = None;
    ui.horizontal_wrapped(|ui| {
        for (index, attachment) in app.view.attachments.iter().enumerate() {
            let is_error = attachment.error.is_some();
            egui::Frame::none()
                .fill(palette.elevated)
                .stroke(Stroke::new(
                     1.0_f32,
                    if is_error {
                        palette.rgba(palette.danger, 120)
                    } else {
                        palette.border
                    },
                ))
                .rounding(Rounding::same(8.0_f32))
                .inner_margin(Margin::symmetric(8.0_f32, 4.0_f32))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                        paint_icon(
                            ui.painter(),
                            rect,
                            Icon::File,
                            if is_error { palette.danger } else { palette.muted },
                            1.3,
                        );
                        let label = if is_error {
                            format!("{}", attachment.name)
                        } else {
                            attachment.summary()
                        };
                        ui.label(
                            RichText::new(label)
                                .size(sizes.tiny)
                                .color(if is_error { palette.danger } else { palette.muted }),
                        );
                        if icon_button(ui, Icon::Close, &app.theme, "Remove attachment").clicked() {
                            remove = Some(index);
                        }
                    });
                });
        }
        let total = files::total_bytes(&app.view.attachments);
        if total > 0 {
            ui.label(
                RichText::new(format!("{} attached", files::display_name(
                    std::path::Path::new("")
                )))
                .size(sizes.tiny)
                .color(palette.faint),
            );
        }
    });
    if let Some(index) = remove {
        app.actions.push(Action::RemoveAttachment(index));
        app.toast("Attachment removed.", ToastKind::Info);
    }
}
