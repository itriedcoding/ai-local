//! Window shell: top bar, screen routing, toasts and keyboard shortcuts.

use std::time::Duration;

use eframe::egui::{self, Align, FontFamily, Layout, Margin, RichText, Rounding, Stroke};

use super::widgets::{ghost_button, icon_button, paint_icon, Icon};
use super::{about, chat, composer, file_picker, model_picker, settings, sidebar, Action, Screen,
            ToastKind};
use crate::app::App;
use crate::theme::{FAMILY_MEDIUM, FAMILY_SEMIBOLD, SIDEBAR_WIDTH};

const TOP_BAR_HEIGHT: f32 = 48.0;

pub fn frame(app: &mut App, ctx: &egui::Context) {
    shortcuts(app, ctx);
    top_bar(app, ctx);

    let anim = if app.settings.reduce_motion {
        f32::from(app.view.sidebar_open as u8)
    } else {
        ctx.animate_bool_with_time(egui::Id::new("sidebar"), app.view.sidebar_open, 0.16)
    };
    if anim > 0.001 {
        sidebar::show(app, ctx, SIDEBAR_WIDTH * anim);
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(app.theme.palette.bg))
        .show(ctx, |ui| match app.view.screen {
            Screen::Chat => chat_screen(app, ui),
            Screen::Settings => settings::show(ui, app),
            Screen::About => about::show(ui, app),
        });

    if app.view.model_picker_open {
        model_picker::show(app, ctx);
    }
    if app.view.file_browser.is_some() {
        file_picker::show(app, ctx);
    }
    confirmations(app, ctx);
    toasts(app, ctx);
}

fn top_bar(app: &mut App, ctx: &egui::Context) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    egui::TopBottomPanel::top("topbar")
        .exact_height(TOP_BAR_HEIGHT)
        .frame(
            egui::Frame::none()
                .fill(palette.bg)
                .inner_margin(Margin::symmetric(10.0_f32, 0.0_f32)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let toggle = icon_button(ui, Icon::Sidebar, &app.theme, "Toggle sidebar (Ctrl+B)");
                if toggle.clicked() {
                    app.actions.push(Action::ToggleSidebar);
                }
                ui.add_space(4.0);

                if app.view.screen != Screen::Chat {
                    let back = icon_button(ui, Icon::ChevronDown, &app.theme, "Back to chat");
                    if back.clicked() {
                        app.actions.push(Action::SetScreen(Screen::Chat));
                    }
                }

                let title = match app.view.screen {
                    Screen::Chat => app
                        .conv
                        .as_ref()
                        .map(|c| c.title.clone())
                        .unwrap_or_else(|| "New chat".to_string()),
                    Screen::Settings => "Settings".to_string(),
                    Screen::About => "About".to_string(),
                };
                ui.label(
                    RichText::new(title)
                        .size(sizes.small)
                        .color(palette.muted)
                        .family(FontFamily::Name(FAMILY_MEDIUM.into())),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(2.0);
                    if icon_button(ui, Icon::Info, &app.theme, "About").clicked() {
                        app.actions.push(Action::SetScreen(Screen::About));
                    }
                    if icon_button(ui, Icon::Gear, &app.theme, "Settings").clicked() {
                        app.actions.push(Action::SetScreen(Screen::Settings));
                    }
                    model_button(app, ui);
                });
            });
        });
}

/// Compact model selector in the top-right corner.
fn model_button(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    let label = app.active_model_label();
    let width = 200.0_f32.min(ui.available_width() - 90.0).max(120.0);

    let response = egui::Frame::none()
        .fill(palette.elevated)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0_f32))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new(truncate(&label, 26))
                        .size(sizes.small)
                        .family(FontFamily::Name(FAMILY_MEDIUM.into()))
                        .color(palette.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                    paint_icon(ui.painter(), rect, Icon::ChevronDown, palette.muted, 1.4);
                });
            });
        })
        .response;

    let response = response.interact(egui::Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.clicked() {
        app.view.model_picker_open = true;
        app.view.model_query.clear();
    }
    response.on_hover_text(match app.active_model_id() {
        Some(id) => format!("Active model: {id}\nClick to switch"),
        None => "Choose a model".to_string(),
    });
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(max - 1).collect::<String>())
    }
}

fn chat_screen(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;

    // Composer sits at the bottom, above the panel edge.
    egui::TopBottomPanel::bottom("composer")
        .frame(egui::Frame::none().fill(palette.bg))
        .show_inside(ui, |ui| {
            ui.add_space(6.0);
            composer::show(ui, app);
            ui.add_space(10.0);
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(palette.bg))
        .show_inside(ui, |ui| {
            if app.conv.is_none() {
                empty_state(app, ui);
            } else {
                chat::show(ui, app);
            }
        });
}

fn empty_state(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    let height = ui.available_height();
    ui.add_space((height * 0.22).max(20.0));

    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("Vly Chat")
                .size(sizes.heading * 0.82)
                .family(FontFamily::Name(FAMILY_SEMIBOLD.into()))
                .color(palette.text),
        );
        ui.add_space(6.0);
        let subtitle = if app.api.has_key() {
            "Private conversations with the Vly AI Gateway. Everything stays on this PC."
        } else {
            "Add your Vly API key in Settings to start chatting."
        };
        ui.label(RichText::new(subtitle).size(sizes.small).color(palette.muted));
        ui.add_space(22.0);

        let suggestions = [
            ("Explain a codebase", "Explain what this Rust module does, step by step."),
            ("Write & refactor", "Refactor this function to be clearer and faster."),
            ("Summarise a file", "Summarise the attached file in five bullet points."),
            ("Plan something", "Draft a realistic plan for shipping a desktop app in two weeks."),
        ];
        for (title, prompt) in suggestions {
            let button = egui::Button::new(
                RichText::new(title)
                    .size(sizes.small)
                    .color(palette.text)
                    .family(FontFamily::Name(FAMILY_MEDIUM.into())),
            )
            .fill(palette.panel)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .rounding(Rounding::same(10.0_f32))
            .min_size(egui::vec2(300.0, 38.0));
            let response = ui.add(button);
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                if app.conv.is_none() {
                    app.new_chat();
                }
                app.view.composer = prompt.to_string();
                app.view.focus_composer = true;
            }
            ui.add_space(4.0);
        }
    });
}

fn confirmations(app: &mut App, ctx: &egui::Context) {
    if app.view.confirm_clear {
        let confirmed = modal_confirm(
            ctx,
            &app.theme,
            "Delete all conversations?",
            "Every conversation stored on this PC will be removed. This cannot be undone.",
            "Delete all",
            true,
        );
        if confirmed == Some(true) {
            app.view.confirm_clear = false;
            app.actions.push(Action::ClearConversations);
        } else if confirmed == Some(false) {
            app.view.confirm_clear = false;
        }
    }

    if let Some(id) = app.view.confirm_delete.clone() {
        let confirmed = modal_confirm(
            ctx,
            &app.theme,
            "Delete this conversation?",
            "It will be removed from this PC immediately.",
            "Delete",
            true,
        );
        if confirmed == Some(true) {
            app.view.confirm_delete = None;
            app.actions.push(Action::DeleteConversation(id));
        } else if confirmed == Some(false) {
            app.view.confirm_delete = None;
        }
    }

    if app.view.confirm_remove_key {
        let confirmed = modal_confirm(
            ctx,
            &app.theme,
            "Remove the API key?",
            "The key will be deleted from Windows Credential Manager. You can add it again at any time.",
            "Remove key",
            true,
        );
        if confirmed == Some(true) {
            app.view.confirm_remove_key = false;
            app.actions.push(Action::RemoveKey);
        } else if confirmed == Some(false) {
            app.view.confirm_remove_key = false;
        }
    }
}

pub fn modal_confirm(
    ctx: &egui::Context,
    theme: &crate::theme::Theme,
    title: &str,
    body: &str,
    confirm_label: &str,
    destructive: bool,
) -> Option<bool> {
    let mut result = None;
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new(("dim", title)))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            ui.painter().rect_filled(
                screen,
                Rounding::ZERO,
                egui::Color32::from_black_alpha(110),
            );
            // Swallow clicks on the backdrop so the dialog stays modal.
            ui.interact(screen, egui::Id::new(("dim-hit", title)), egui::Sense::click());
        });

    egui::Window::new(title)
        .id(egui::Id::new(("confirm", title)))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(theme.palette.elevated)
                .stroke(Stroke::new(1.0_f32, theme.palette.border))
                .rounding(Rounding::same(14.0_f32))
                .inner_margin(Margin::same(18.0_f32)),
        )
        .show(ctx, |ui| {
            ui.set_max_width(360.0);
            ui.label(
                RichText::new(title)
                    .size(theme.sizes.heading * 0.72)
                    .family(FontFamily::Name(FAMILY_SEMIBOLD.into()))
                    .color(theme.palette.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(body)
                    .size(theme.sizes.small)
                    .color(theme.palette.muted),
            );
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let confirm_text = RichText::new(confirm_label)
                        .size(theme.sizes.small)
                        .color(if destructive {
                            theme.palette.danger
                        } else {
                            theme.palette.text
                        })
                        .family(FontFamily::Name(FAMILY_MEDIUM.into()));
                    if ui
                        .add(
                            egui::Button::new(confirm_text)
                                .fill(theme.palette.elevated)
                                .stroke(Stroke::new(1.0_f32, theme.palette.border))
                                .rounding(Rounding::same(8.0_f32)),
                        )
                        .clicked()
                    {
                        result = Some(true);
                    }
                    if ghost_button(ui, "Cancel", theme).clicked() {
                        result = Some(false);
                    }
                });
            });
        });
    result
}

fn toasts(app: &mut App, ctx: &egui::Context) {
    let Some((text, kind, at)) = app
        .view
        .toast
        .as_ref()
        .map(|t| (t.text.clone(), t.kind, t.at))
    else {
        return;
    };
    let age = at.elapsed();
    if age > Duration::from_millis(4200) {
        app.view.toast = None;
        return;
    }
    let fade = if age > Duration::from_millis(3400) {
        1.0 - ((age.as_millis() - 3400) as f32 / 800.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let color = match kind {
        ToastKind::Success => app.theme.palette.success,
        ToastKind::Error => app.theme.palette.danger,
        ToastKind::Info => app.theme.palette.muted,
    };
    ctx.request_repaint_after(Duration::from_millis(120));
    egui::Area::new(egui::Id::new("toast"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -92.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(app.theme.palette.elevated)
                .stroke(Stroke::new(
                     1.0_f32,
                    app.theme.palette.rgba(app.theme.palette.border, (255.0 * fade) as u8),
                ))
                .rounding(Rounding::same(9.0_f32))
                .inner_margin(Margin::symmetric(14.0_f32, 9.0_f32))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(text)
                            .size(app.theme.sizes.small)
                            .color(app.theme.palette.rgba(color, (255.0 * fade) as u8)),
                    );
                });
        });
}

fn shortcuts(app: &mut App, ctx: &egui::Context) {
    use egui::{Key, Modifiers};
    let (new_chat, toggle_sidebar, settings, escape, send_shortcut) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::CTRL, Key::N),
            i.consume_key(Modifiers::CTRL, Key::B),
            i.consume_key(Modifiers::CTRL, Key::Comma),
            i.key_pressed(Key::Escape),
            i.consume_key(Modifiers::CTRL, Key::Enter),
        )
    });
    if new_chat {
        app.actions.push(Action::NewChat);
    }
    if toggle_sidebar {
        app.actions.push(Action::ToggleSidebar);
    }
    if send_shortcut && app.view.screen == Screen::Chat {
        app.actions.push(Action::Send);
    }
    if settings {
        app.actions.push(Action::SetScreen(Screen::Settings));
    }
    if escape {
        if app.view.model_picker_open {
            app.view.model_picker_open = false;
        } else if app.view.file_browser.is_some() {
            app.actions.push(Action::CloseFileBrowser);
        } else if app.view.editing.is_some() {
            app.actions.push(Action::CancelEdit);
        } else if app.view.is_streaming() {
            app.actions.push(Action::Stop);
        } else if app.view.screen != Screen::Chat {
            app.actions.push(Action::SetScreen(Screen::Chat));
        }
    }
}
