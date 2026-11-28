//! Conversation sidebar: new chat, search, history list and status footer.

use eframe::egui::{self, Align, FontFamily, Layout, Margin, RichText, Rounding, Stroke, Vec2};

use super::widgets::{hairline, icon_button, paint_icon, Icon};
use super::{Action, Screen};
use crate::app::App;
use crate::theme::{FAMILY_MEDIUM, FAMILY_SEMIBOLD};
use crate::util;

pub fn show(app: &mut App, ctx: &egui::Context, width: f32) {
    let palette = app.theme.palette;
    egui::SidePanel::left("sidebar")
        .exact_width(width.max(1.0))
        .resizable(false)
        .frame(
            egui::Frame::none()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(10.0_f32, 10.0_f32)),
        )
        .show(ctx, |ui| {
            header(app, ui);
            // Explicit heights keep the footer pinned without nested panels.
            let footer_height = 74.0;
            let list_height = (ui.available_height() - footer_height - 6.0).max(60.0);
            list(app, ui, list_height);
            footer(app, ui);
            // Right edge separator, drawn last so it sits on top.
            let rect = ui.max_rect();
            ui.painter().vline(
                rect.right() + 10.0,
                rect.y_range(),
                Stroke::new(1.0_f32, palette.border),
            );
        });
}

fn header(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;

    let new_chat = egui::Frame::none()
        .fill(palette.elevated)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(9.0_f32))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.add_space(0.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                paint_icon(ui.painter(), rect, Icon::Plus, palette.muted, 1.6);
                ui.add_space(2.0);
                ui.label(
                    RichText::new("New chat")
                        .size(sizes.small)
                        .color(palette.text)
                        .family(FontFamily::Name(FAMILY_MEDIUM.into())),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new("ctrl n").size(sizes.tiny).color(palette.faint));
                });
            });
            ui.add_space(8.0);
        })
        .response
        .interact(egui::Sense::click());
    if new_chat.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if new_chat.clicked() {
        app.actions.push(Action::NewChat);
    }

    ui.add_space(8.0);
    search_field(app, ui);
    ui.add_space(8.0);
}

fn search_field(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    let response = egui::Frame::none()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0_f32))
        .inner_margin(Margin::symmetric(8.0_f32, 5.0_f32))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                paint_icon(ui.painter(), rect, Icon::Search, palette.faint, 1.4);
                let edit = egui::TextEdit::singleline(&mut app.view.search)
                    .hint_text(RichText::new("Search chats").size(sizes.small).color(palette.faint))
                    .frame(false)
                    .desired_width(ui.available_width() - 20.0)
                    .text_color(palette.text)
                    .font(egui::FontId::proportional(sizes.small));
                let inner = ui.add(edit);
                if !app.view.search.is_empty() {
                    if icon_button(ui, Icon::Close, &app.theme, "Clear search").clicked() {
                        app.view.search.clear();
                        app.view.search_hits.clear();
                    }
                }
                inner
            })
            .inner
        })
        .inner;
    if response.changed() {
        app.on_search_changed();
    }
}

fn list(app: &mut App, ui: &mut egui::Ui, max_height: f32) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    let search = app.view.search.trim().to_lowercase();
    let active_id = app.conv.as_ref().map(|c| c.id.clone());

    egui::ScrollArea::vertical()
        .max_height(max_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(2.0);

            if !search.is_empty() {
                let hits = app.view.search_hits.clone();
                if hits.is_empty() {
                    ui.label(
                        RichText::new("No matches")
                            .size(sizes.small)
                            .color(palette.faint),
                    );
                    if app.view.search_rx.is_some() {
                        ui.label(
                            RichText::new("Searching…")
                                .size(sizes.tiny)
                                .color(palette.faint),
                        );
                    }
                }
                for hit in hits {
                    let active = active_id.as_deref() == Some(hit.id.as_str());
                    let clicked = conv_row(
                        ui,
                        app,
                        &hit.id,
                        &hit.title,
                        &hit.snippet,
                        active,
                        hit.updated_at,
                    );
                    if clicked {
                        app.actions.push(Action::OpenConversation(hit.id.clone()));
                    }
                }
                return;
            }

            let metas: Vec<_> = app.convs.clone();
            if metas.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("No conversations yet.")
                        .size(sizes.small)
                        .color(palette.faint),
                );
                return;
            }

            let mut last_day = String::new();
            for meta in metas {
                let day = util::day_label(meta.updated_at);
                if day != last_day {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(day.to_uppercase())
                            .size(sizes.tiny)
                            .color(palette.faint)
                            .family(FontFamily::Name(FAMILY_MEDIUM.into())),
                    );
                    ui.add_space(2.0);
                    last_day = day;
                }
                let active = active_id.as_deref() == Some(meta.id.as_str());
                let clicked = conv_row(
                    ui,
                    app,
                    &meta.id,
                    &meta.title,
                    &meta.preview,
                    active,
                    meta.updated_at,
                );
                if clicked {
                    app.actions.push(Action::OpenConversation(meta.id.clone()));
                }
            }
            ui.add_space(8.0);
        });
}

/// One conversation row. Returns `true` when the row itself was clicked.
fn conv_row(
    ui: &mut egui::Ui,
    app: &mut App,
    id: &str,
    title: &str,
    preview: &str,
    active: bool,
    updated_at: i64,
) -> bool {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;

    let renaming = app
        .view
        .renaming
        .as_ref()
        .map(|(rid, _)| rid == id)
        .unwrap_or(false);

    if renaming {
        let mut commit = false;
        let mut cancel = false;
        let mut text = app
            .view
            .renaming
            .as_ref()
            .map(|(_, t)| t.clone())
            .unwrap_or_default();
        egui::Frame::none()
            .fill(palette.elevated)
            .rounding(Rounding::same(7.0_f32))
            .inner_margin(Margin::symmetric(7.0_f32, 5.0_f32))
            .show(ui, |ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .desired_width(ui.available_width())
                        .frame(false)
                        .font(egui::FontId::proportional(sizes.small)),
                );
                edit.request_focus();
                if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    commit = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    cancel = true;
                }
            });
        if let Some((_, buffer)) = &mut app.view.renaming {
            *buffer = text.clone();
        }
        if commit {
            app.view.renaming = None;
            app.actions.push(Action::RenameConversation {
                id: id.to_string(),
                title: text,
            });
        } else if cancel {
            app.view.renaming = None;
        }
        return false;
    }

    let fill = if active { palette.active } else { egui::Color32::TRANSPARENT };
    let response = egui::Frame::none()
        .fill(fill)
        .rounding(Rounding::same(7.0_f32))
        .inner_margin(Margin::symmetric(8.0_f32, 6.0_f32))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - 4.0);
                    ui.label(
                        RichText::new(truncate(title, 30))
                            .size(sizes.small)
                            .color(if active { palette.text } else { palette.text })
                            .family(FontFamily::Name(if active {
                                FAMILY_SEMIBOLD
                            } else {
                                FAMILY_MEDIUM
                            }
                            .into())),
                    );
                    ui.label(
                        RichText::new(if preview.is_empty() {
                            util::relative_time(updated_at)
                        } else {
                            format!("{} · {}", truncate(preview, 40), util::relative_time(updated_at))
                        })
                        .size(sizes.tiny)
                        .color(palette.faint),
                    );
                });
            });
        })
        .response;

    let hovered = response.hovered();
    let reply = response.interact(egui::Sense::click());
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // Hover actions drawn on top of the row's right edge.
    if hovered {
        let rect = egui::Rect::from_min_size(
            egui::pos2(response.rect.right() - 52.0, response.rect.top() + 4.0),
            Vec2::new(48.0, response.rect.height() - 8.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::right_to_left(Align::Center)),
        );
        child.painter().rect_filled(
            egui::Rect::from_min_size(rect.min, Vec2::new(52.0, rect.height())),
            Rounding::same(6.0_f32),
            if active { palette.active } else { palette.panel },
        );
        if icon_button(&mut child, Icon::Trash, &app.theme, "Delete").clicked() {
            app.view.confirm_delete = Some(id.to_string());
        }
        if icon_button(&mut child, Icon::Pencil, &app.theme, "Rename").clicked() {
            app.view.renaming = Some((id.to_string(), title.to_string()));
        }
    }

    reply.clicked()
}

fn footer(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;

    ui.vertical(|ui| {
            ui.add_space(6.0);
            hairline(ui, &app.theme);
            ui.add_space(6.0);

            let (dot_color, label) = status_label(app);
            let response = ui
                .horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.5, dot_color);
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(label)
                            .size(sizes.tiny)
                            .color(palette.muted),
                    );
                })
                .response;
            if response.interact(egui::Sense::click()).clicked() {
                app.actions.push(Action::SetScreen(Screen::Settings));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if icon_button(ui, Icon::Refresh, &app.theme, "Refresh models").clicked() {
                    app.actions.push(Action::RefreshModels);
                }
                ui.label(
                    RichText::new(format!(
                        "{} model{}",
                        app.api.models.len(),
                        if app.api.models.len() == 1 { "" } else { "s" }
                    ))
                    .size(sizes.tiny)
                    .color(palette.faint),
                );
            });
        });
}

pub fn status_label(app: &App) -> (egui::Color32, String) {
    let palette = app.theme.palette;
    use crate::app::ConnStatus;
    match app.api.status {
        ConnStatus::NoKey => (palette.warning, "Add API key".to_string()),
        ConnStatus::Unknown => (palette.faint, "API key stored".to_string()),
        ConnStatus::Checking => (palette.muted, "Checking connection…".to_string()),
        ConnStatus::Connected => (palette.success, "Connected to Vly".to_string()),
        ConnStatus::Failed => (palette.danger, "Connection failed".to_string()),
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(max.saturating_sub(1)).collect::<String>())
    }
}
