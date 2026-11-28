//! Conversation view: messages, streaming output and per-message actions.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::time::Duration;

use eframe::egui::{self, Align, FontFamily, Label, Layout, Margin, RichText, Rounding, Stroke};

use super::markdown::{self, Block};
use super::render::{self, MarkdownAction};
use super::widgets::{ghost_button, hairline, icon_button, primary_button, Icon};
use super::{Action, Screen, ViewState};
use crate::app::App;
use crate::model::{Message, Role, Settings};
use crate::theme::{Theme, FAMILY_MEDIUM, CONTENT_MAX_WIDTH};
use crate::util;

/// Messages rendered at once by default; older ones stay on disk and can be
/// revealed, which keeps very long conversations responsive.
const VISIBLE_TAIL: usize = 80;

#[derive(Default, Clone)]
struct MdCache {
    entries: HashMap<String, (u64, Vec<Block>)>,
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let App {
        conv,
        view,
        theme,
        settings,
        actions,
        ..
    } = app;

    let palette = theme.palette;
    let full_width = ui.available_width();
    let content_width = CONTENT_MAX_WIDTH.min((full_width - 48.0).max(320.0));
    let left_pad = ((full_width - content_width) * 0.5).max(10.0);
    let stick = view.scroll_to_bottom || view.is_streaming();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(stick)
        .show(ui, |ui| {
            ui.add_space(14.0);

            let total = conv.as_ref().map(|c| c.messages.len()).unwrap_or(0);
            let hidden = if view.show_all_messages {
                0
            } else {
                total.saturating_sub(VISIBLE_TAIL)
            };

            if hidden > 0 {
                ui.horizontal(|ui| {
                    ui.add_space(left_pad);
                    let text = RichText::new(format!("Show {hidden} earlier messages"))
                        .size(theme.sizes.small)
                        .color(palette.muted);
                    if ui.add(egui::Button::new(text).frame(false)).clicked() {
                        actions.push(Action::ToggleShowAllMessages);
                    }
                });
                ui.add_space(6.0);
            }

            if let Some(conv) = conv.as_ref() {
                let start = hidden.min(conv.messages.len());
                for index in start..conv.messages.len() {
                    let message = &conv.messages[index];
                    let is_last = index + 1 == conv.messages.len();
                    message_view(
                        ui,
                        theme,
                        settings,
                        view,
                        message,
                        is_last,
                        content_width,
                        left_pad,
                        actions,
                    );
                }
            }
            ui.add_space(18.0);
        });

    view.scroll_to_bottom = false;
}

#[allow(clippy::too_many_arguments)]
fn message_view(
    ui: &mut egui::Ui,
    theme: &Theme,
    settings: &Settings,
    view: &mut ViewState,
    message: &Message,
    is_last: bool,
    width: f32,
    left_pad: f32,
    actions: &mut Vec<Action>,
) {
    let palette = theme.palette;
    let sizes = theme.sizes;
    let editing = view
        .editing
        .as_ref()
        .map(|(id, _)| id == &message.id)
        .unwrap_or(false);
    let streaming_here = view
        .streaming
        .as_ref()
        .map(|s| s.message_id == message.id)
        .unwrap_or(false);
    let cancel_requested = view
        .streaming
        .as_ref()
        .filter(|s| s.message_id == message.id)
        .map(|s| s.cancel_requested)
        .unwrap_or(false);

    ui.horizontal(|ui| {
        ui.add_space(left_pad);
        ui.vertical(|ui| {
            ui.set_width(width);

            ui.horizontal(|ui| {
                let name = match message.role {
                    Role::User => "You".to_string(),
                    Role::Assistant => message
                        .model
                        .as_deref()
                        .map(short_model)
                        .unwrap_or_else(|| "Assistant".to_string()),
                    Role::System => "System".to_string(),
                };
                ui.label(
                    RichText::new(name)
                        .size(sizes.tiny)
                        .color(palette.muted)
                        .family(FontFamily::Name(FAMILY_MEDIUM.into())),
                );
                if settings.show_timestamps {
                    ui.label(
                        RichText::new(util::time_of_day(message.created_at))
                            .size(sizes.tiny)
                            .color(palette.faint),
                    );
                }
                if message.stopped {
                    ui.label(RichText::new("stopped").size(sizes.tiny).color(palette.faint));
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Copy, theme, "Copy message").clicked() {
                        actions.push(Action::CopyText(message.content.clone()));
                    }
                    if message.role == Role::Assistant && is_last && !streaming_here {
                        if icon_button(ui, Icon::Regenerate, theme, "Regenerate").clicked() {
                            actions.push(Action::Regenerate);
                        }
                    }
                    if message.role == Role::User && !editing {
                        if icon_button(ui, Icon::Pencil, theme, "Edit & resend").clicked() {
                            actions.push(Action::BeginEdit(message.id.clone()));
                        }
                    }
                });
            });
            ui.add_space(4.0);

            if !message.attachments.is_empty() {
                for attachment in &message.attachments {
                    let color = if attachment.error.is_some() {
                        palette.danger
                    } else {
                        palette.muted
                    };
                    let text = attachment
                        .error
                        .as_deref()
                        .map(|e| format!("{} – {}", attachment.name, e))
                        .unwrap_or_else(|| attachment.summary());
                    ui.label(RichText::new(text).size(sizes.tiny).color(color));
                }
                ui.add_space(4.0);
            }

            if editing {
                edit_box(ui, theme, view, message, actions, width);
            } else if message.role == Role::User {
                egui::Frame::none()
                    .fill(palette.elevated)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .rounding(Rounding::same(12.0_f32))
                    .inner_margin(Margin::symmetric(14.0_f32, 10.0_f32))
                    .show(ui, |ui| {
                        ui.set_width(width - 30.0);
                        ui.add(
                            Label::new(
                                RichText::new(&message.content)
                                    .size(sizes.base)
                                    .color(palette.text),
                            )
                            .selectable(true)
                            .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    });
            } else if message.content.is_empty() {
                if streaming_here {
                    thinking(ui, theme, cancel_requested);
                }
            } else {
                let md_actions = render_cached(ui, theme, &message.id, &message.content);
                for action in md_actions {
                    match action {
                        MarkdownAction::CopyCode(code) => actions.push(Action::CopyText(code)),
                        MarkdownAction::OpenLink(url) => actions.push(Action::OpenUrl(url)),
                    }
                }
                if streaming_here {
                    blinking_cursor(ui, theme);
                }
            }

            if let Some(error) = &message.error {
                ui.add_space(6.0);
                egui::Frame::none()
                    .fill(palette.elevated)
                    .stroke(Stroke::new(1.0_f32, palette.rgba(palette.danger, 90)))
                    .rounding(Rounding::same(10.0_f32))
                    .inner_margin(Margin::symmetric(12.0_f32, 9.0_f32))
                    .show(ui, |ui| {
                        ui.label(RichText::new(error).size(sizes.small).color(palette.danger));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let retry = RichText::new("Try again")
                                .size(sizes.small)
                                .color(palette.text)
                                .family(FontFamily::Name(FAMILY_MEDIUM.into()));
                            if ui.add(egui::Button::new(retry).frame(false)).clicked() {
                                actions.push(Action::RetryLast);
                            }
                            if ghost_button(ui, "Settings", theme).clicked() {
                                actions.push(Action::SetScreen(Screen::Settings));
                            }
                        });
                    });
            }

            if message.role == Role::Assistant
                && !streaming_here
                && (message.prompt_tokens > 0 || message.completion_tokens > 0)
            {
                let mut parts = Vec::new();
                if message.prompt_tokens > 0 {
                    parts.push(format!("{} in", message.prompt_tokens));
                }
                if message.completion_tokens > 0 {
                    parts.push(format!("{} out", message.completion_tokens));
                }
                if message.duration_ms > 0 {
                    parts.push(format!("{:.1}s", message.duration_ms as f64 / 1000.0));
                }
                ui.label(
                    RichText::new(parts.join(" · "))
                        .size(sizes.tiny)
                        .color(palette.faint),
                );
            }

            ui.add_space(16.0);
            if message.role == Role::User {
                hairline(ui, theme);
                ui.add_space(10.0);
            }
        });
    });
}

fn edit_box(
    ui: &mut egui::Ui,
    theme: &Theme,
    view: &mut ViewState,
    message: &Message,
    actions: &mut Vec<Action>,
    width: f32,
) {
    let sizes = theme.sizes;
    let Some((_, buffer)) = view.editing.as_mut() else {
        return;
    };
    let response = ui.add(
        egui::TextEdit::multiline(buffer)
            .desired_width(width)
            .desired_rows(3)
            .frame(true)
            .font(egui::FontId::proportional(sizes.base)),
    );
    if !response.has_focus() {
        response.request_focus();
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let ready = !buffer.trim().is_empty();
        if primary_button(ui, "Save & resend", theme, ready).clicked() {
            actions.push(Action::CommitEdit {
                id: message.id.clone(),
                text: buffer.clone(),
            });
        }
        if ghost_button(ui, "Cancel", theme).clicked() {
            actions.push(Action::CancelEdit);
        }
        let hint = if ui.input(|i| i.modifiers.shift) {
            "Shift+Enter for a new line"
        } else {
            "Enter to send"
        };
        ui.label(
            RichText::new(hint)
                .size(sizes.tiny)
                .color(theme.palette.faint),
        );
    });
    if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift) {
        actions.push(Action::CommitEdit {
            id: message.id.clone(),
            text: buffer.clone(),
        });
    }
}

fn render_cached(ui: &mut egui::Ui, theme: &Theme, key: &str, content: &str) -> Vec<MarkdownAction> {
    let hash = hash_str(content);
    let id = egui::Id::new("markdown-cache");
    let ctx = ui.ctx().clone();
    ctx.data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<MdCache>(id);
        if cache.entries.len() > 240 {
            cache.entries.clear();
        }
        let entry = cache
            .entries
            .entry(key.to_string())
            .or_insert_with(|| (hash, markdown::parse(content)));
        if entry.0 != hash {
            *entry = (hash, markdown::parse(content));
        }
        render::render_blocks(ui, &entry.1, theme)
    })
}

fn hash_str(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn thinking(ui: &mut egui::Ui, theme: &Theme, cancel_requested: bool) {
    let phase = ui.ctx().input(|i| i.time) as f32;
    let dots = match (phase * 2.4) as usize % 4 {
        0 => "·",
        1 => "··",
        2 => "···",
        _ => "····",
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("Thinking {}", dots))
                .size(theme.sizes.small)
                .color(theme.palette.muted),
        );
        if cancel_requested {
            ui.label(
                RichText::new("stopping…")
                    .size(theme.sizes.tiny)
                    .color(theme.palette.faint),
            );
        }
    });
    ui.ctx().request_repaint_after(Duration::from_millis(120));
}

fn blinking_cursor(ui: &mut egui::Ui, theme: &Theme) {
    ui.ctx().request_repaint_after(Duration::from_millis(100));
    ui.add_space(2.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(7.0, theme.sizes.base), egui::Sense::hover());
    if (ui.ctx().input(|i| i.time) * 2.0) as i64 % 2 == 0 {
        ui.painter()
            .rect_filled(rect, Rounding::same(1.0_f32), theme.palette.muted);
    }
}

fn short_model(id: &str) -> String {
    let tail = id.split('/').next_back().unwrap_or(id);
    crate::model::title_case(tail)
}
