//! Settings page.

use eframe::egui::{self, Align, FontFamily, Layout, Margin, RichText, Rounding, Stroke};

use super::shell::modal_confirm;
use super::sidebar::status_label;
use super::widgets::{ghost_button, hairline, icon_button, primary_button, section_title, warn, Icon};
use super::{Action, Screen, ToastKind};
use crate::app::{App, ConnStatus};
use crate::model::ThemeMode;
use crate::platform;
use crate::theme::{Theme, FAMILY_MEDIUM, FAMILY_SEMIBOLD};

const PAGE_WIDTH: f32 = 720.0;

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let palette = app.theme.palette;
    let full = ui.available_width();
    let width = PAGE_WIDTH.min((full - 48.0).max(320.0));
    let pad = ((full - width) * 0.5).max(10.0);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.label(
                    RichText::new("Settings")
                        .size(app.theme.sizes.heading)
                        .family(FontFamily::Name(FAMILY_SEMIBOLD.into()))
                        .color(palette.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new("The API key is stored by Windows, never in a file.")
                        .size(app.theme.sizes.small)
                        .color(palette.muted),
                );
                ui.add_space(18.0);

                account(app, ui);
                ui.add_space(10.0);
                model_section(app, ui);
                ui.add_space(10.0);
                generation(app, ui);
                ui.add_space(10.0);
                appearance(app, ui);
                ui.add_space(10.0);
                privacy(app, ui);
                ui.add_space(10.0);
                footer(app, ui);
                ui.add_space(30.0);
            });
        });
    });

    if app.view.confirm_clear {
        if modal_confirm(
            ui.ctx(),
            &app.theme,
            "Delete all conversations?",
            "Every conversation stored on this PC will be removed. This cannot be undone.",
            "Delete all",
            true,
        ) == Some(true)
        {
            app.view.confirm_clear = false;
            app.actions.push(Action::ClearConversations);
        }
    }
}

fn card<R>(theme: &Theme, ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui) -> R) {
    let palette = theme.palette;
    egui::Frame::none()
        .fill(palette.panel)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(12.0_f32))
        .inner_margin(Margin::symmetric(16.0_f32, 14.0_f32))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, title, theme);
            content(ui);
        });
}

fn account(app: &mut App, ui: &mut egui::Ui) {
    let sizes = app.theme.sizes;
    let palette = app.theme.palette;
    let theme = app.theme;
    card(&theme, ui, "Vly API KEY", |ui| {
        let (dot, label) = status_label(app);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
            ui.painter().circle_filled(rect.center(), 3.5, dot);
            ui.label(RichText::new(label).size(sizes.small).color(palette.text));
        });
        if !app.api.detail.is_empty() {
            ui.add_space(2.0);
            warn(
                ui,
                &app.api.detail,
                &app.theme,
                app.api.status == ConnStatus::Failed,
            );
        }
        ui.add_space(8.0);

        match app.api.masked_key() {
            Some(masked) => {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(masked)
                            .size(sizes.small)
                            .family(FontFamily::Monospace)
                            .color(palette.muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, "Remove", &app.theme).clicked() {
                            app.view.confirm_remove_key = true;
                        }
                        if ghost_button(ui, "Replace", &app.theme).clicked() {
                            app.view.key_input = String::new();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ghost_button(ui, "Check connection", &app.theme).clicked() {
                        app.actions.push(Action::RefreshModels);
                    }
                    if app.api.loading_models {
                        ui.label(
                            RichText::new("checking…")
                                .size(sizes.tiny)
                                .color(palette.faint),
                        );
                    }
                });
            }
            None => {
                ui.label(
                    RichText::new("Paste the deployment token from your vly.ai dashboard.")
                        .size(sizes.small)
                        .color(palette.muted),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let edit = egui::TextEdit::singleline(&mut app.view.key_input)
                        .hint_text("Vly API key")
                        .password(true)
                        .desired_width(ui.available_width() - 110.0)
                        .font(egui::FontId::proportional(sizes.small));
                    let response = ui.add(edit);
                    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        app.actions.push(Action::SaveKey);
                    }
                    if primary_button(ui, "Save key", &app.theme, !app.view.key_input.trim().is_empty())
                        .clicked()
                    {
                        app.actions.push(Action::SaveKey);
                    }
                });
            }
        }

        // Replace flow: show the field again while typing a new key.
        if app.api.has_key() && !app.view.key_input.is_empty() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let edit = egui::TextEdit::singleline(&mut app.view.key_input)
                    .hint_text("New key")
                    .password(true)
                    .desired_width(ui.available_width() - 110.0)
                    .font(egui::FontId::proportional(sizes.small));
                ui.add(edit);
                if primary_button(ui, "Update", &app.theme, true).clicked() {
                    app.actions.push(Action::SaveKey);
                }
            });
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("Gateway {}", platform::gateway_url()))
                .size(sizes.tiny)
                .color(palette.faint)
                .family(FontFamily::Monospace),
        );
    });
}

fn model_section(app: &mut App, ui: &mut egui::Ui) {
    let sizes = app.theme.sizes;
    let palette = app.theme.palette;
    let theme = app.theme;
    card(&theme, ui, "MODEL", |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(app.active_model_label())
                        .size(sizes.base)
                        .family(FontFamily::Name(FAMILY_MEDIUM.into()))
                        .color(palette.text),
                );
                let detail = app
                    .active_model_id()
                    .and_then(|id| app.model_info(&id))
                    .map(|m| {
                        let mut parts = vec![m.provider_label()];
                        if let Some(ctx) = m.context_label() {
                            parts.push(ctx);
                        }
                        if let Some(cost) = m.cost_label() {
                            parts.push(cost);
                        }
                        parts.push(m.id.clone());
                        parts.join(" · ")
                    })
                    .unwrap_or_else(|| {
                        if app.api.has_key() {
                            "No model selected yet".to_string()
                        } else {
                            "Add an API key to load models".to_string()
                        }
                    });
                ui.label(RichText::new(detail).size(sizes.tiny).color(palette.faint));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, "Change", &app.theme).clicked() {
                    app.view.model_picker_open = true;
                    app.view.model_query.clear();
                }
                if icon_button(ui, Icon::Refresh, &app.theme, "Refresh model list").clicked() {
                    app.actions.push(Action::RefreshModels);
                }
            });
        });
        ui.add_space(8.0);
        hairline(ui, &app.theme);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let is_default = app
                .settings
                .default_model
                .as_deref()
                .map(|id| Some(id.to_string()) == app.active_model_id())
                .unwrap_or(false);
            let label = if is_default {
                "This is your default model"
            } else {
                "Use for new chats"
            };
            if ghost_button(ui, label, &app.theme).clicked() {
                if let Some(id) = app.active_model_id() {
                    app.settings.default_model = Some(id);
                    app.mark_settings_dirty();
                    app.toast("Default model updated.", ToastKind::Success);
                }
            }
            ui.label(
                RichText::new(format!("{} available", app.api.models.len()))
                    .size(sizes.tiny)
                    .color(palette.faint),
            );
        });
    });
}

fn generation(app: &mut App, ui: &mut egui::Ui) {
    let sizes = app.theme.sizes;
    let palette = app.theme.palette;
    let temperature_supported = app.temperature_supported();
    let max_tokens_supported = app.max_tokens_supported();
    let model_max = app.max_output_limit();

    let theme = app.theme;

    card(&theme, ui, "GENERATION", |ui| {
        if temperature_supported {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Temperature").size(sizes.small).color(palette.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut value = app.settings.temperature;
                    let slider = egui::Slider::new(&mut value, 0.0..=2.0)
                        .step_by(0.05)
                        .custom_formatter(|v, _| format!("{v:.2}"))
                        .trailing_fill(true);
                    if ui.add_sized([220.0, 18.0], slider).changed() {
                        app.settings.temperature = value;
                        app.mark_settings_dirty();
                    }
                });
            });
            ui.label(
                RichText::new("Lower is focused and literal; higher is more creative.")
                    .size(sizes.tiny)
                    .color(palette.faint),
            );
            ui.add_space(8.0);
        }

        if max_tokens_supported {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Max output tokens")
                        .size(sizes.small)
                        .color(palette.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut value = app.settings.max_tokens.unwrap_or(0) as i64;
                    let limit = model_max.unwrap_or(200_000).min(200_000) as i64;
                    let drag = egui::DragValue::new(&mut value)
                        .range(0..=limit)
                        .speed(64.0)
                        .custom_formatter(|v, _| {
                            if v <= 0.0 {
                                "model default".to_string()
                            } else {
                                format!("{}", v as i64)
                            }
                        });
                    if ui.add(drag).changed() {
                        app.settings.max_tokens = if value <= 0 { None } else { Some(value as u32) };
                        app.mark_settings_dirty();
                    }
                });
            });
            if let Some(max) = model_max {
                ui.label(
                    RichText::new(format!("This model supports up to {max} output tokens."))
                        .size(sizes.tiny)
                        .color(palette.faint),
                );
            }
            ui.add_space(8.0);
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new("System prompt").size(sizes.small).color(palette.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !app.settings.system_prompt.is_empty()
                    && ghost_button(ui, "Clear", &app.theme).clicked()
                {
                    app.settings.system_prompt.clear();
                    app.mark_settings_dirty();
                }
            });
        });
        let response = ui.add(
            egui::TextEdit::multiline(&mut app.settings.system_prompt)
                .desired_width(ui.available_width())
                .desired_rows(3)
                .hint_text("You are a concise, precise assistant…")
                .font(egui::FontId::proportional(sizes.small)),
        );
        if response.changed() {
            app.mark_settings_dirty();
        }
        ui.label(
            RichText::new("Sent with every request, before your messages.")
                .size(sizes.tiny)
                .color(palette.faint),
        );
        ui.add_space(10.0);

        let mut stream = app.settings.stream;
        if ui.checkbox(&mut stream, RichText::new("Stream responses").size(sizes.small)).changed() {
            app.settings.stream = stream;
            app.mark_settings_dirty();
        }
        let mut send_on_enter = app.settings.send_on_enter;
        if ui
            .checkbox(
                &mut send_on_enter,
                RichText::new("Enter sends the message").size(sizes.small),
            )
            .changed()
        {
            app.settings.send_on_enter = send_on_enter;
            app.mark_settings_dirty();
        }
    });
}

fn appearance(app: &mut App, ui: &mut egui::Ui) {
    let sizes = app.theme.sizes;
    let palette = app.theme.palette;
    let theme = app.theme;
    card(&theme, ui, "APPEARANCE", |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Theme").size(sizes.small).color(palette.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for mode in ThemeMode::ALL.iter().rev() {
                    let selected = app.settings.theme == *mode;
                    let text = RichText::new(mode.label())
                        .size(sizes.small)
                        .color(if selected { palette.text } else { palette.muted });
                    let fill = if selected { palette.elevated } else { egui::Color32::TRANSPARENT };
                    let response = ui.add(
                        egui::Button::new(text)
                            .fill(fill)
                            .stroke(Stroke::new(
                                 1.0_f32,
                                if selected { palette.border } else { egui::Color32::TRANSPARENT },
                            ))
                            .rounding(Rounding::same(7.0_f32)),
                    );
                    if response.clicked() {
                        app.settings.theme = *mode;
                        app.mark_settings_dirty();
                    }
                }
            });
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Font size").size(sizes.small).color(palette.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut scale = app.settings.font_scale;
                let slider = egui::Slider::new(&mut scale, 0.85..=1.4)
                    .step_by(0.05)
                    .custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32))
                    .trailing_fill(true);
                if ui.add_sized([220.0, 18.0], slider).changed() {
                    app.settings.font_scale = scale;
                    app.mark_settings_dirty();
                }
            });
        });
        ui.label(
            RichText::new("Preview: The quick brown fox jumps over the lazy dog.")
                .size(sizes.base)
                .color(palette.muted),
        );
        ui.add_space(10.0);

        let mut timestamps = app.settings.show_timestamps;
        if ui
            .checkbox(&mut timestamps, RichText::new("Show message timestamps").size(sizes.small))
            .changed()
        {
            app.settings.show_timestamps = timestamps;
            app.mark_settings_dirty();
        }
        let mut motion = app.settings.reduce_motion;
        if ui
            .checkbox(&mut motion, RichText::new("Reduce animations").size(sizes.small))
            .changed()
        {
            app.settings.reduce_motion = motion;
            app.mark_settings_dirty();
        }
    });
}

fn privacy(app: &mut App, ui: &mut egui::Ui) {
    let sizes = app.theme.sizes;
    let palette = app.theme.palette;
    let theme = app.theme;
    card(&theme, ui, "DATA & PRIVACY", |ui| {
        ui.label(
            RichText::new("Conversations are stored as plain JSON on this PC and only leave it as the context of a request you send.")
                .size(sizes.small)
                .color(palette.muted),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(app.store_root().display().to_string())
                    .size(sizes.tiny)
                    .family(FontFamily::Monospace)
                    .color(palette.faint),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, "Open folder", &app.theme).clicked() {
                    platform::open_url(&app.store_root().display().to_string());
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} conversations on disk", app.convs.len().max(app.store.conversation_count())))
                    .size(sizes.small)
                    .color(palette.muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let danger_text = RichText::new("Clear all conversations")
                    .size(sizes.small)
                    .color(palette.danger);
                if ui
                    .add(egui::Button::new(danger_text).frame(false))
                    .clicked()
                {
                    app.view.confirm_clear = true;
                }
            });
        });
    });
}

fn footer(app: &mut App, ui: &mut egui::Ui) {
    let sizes = app.theme.sizes;
    let palette = app.theme.palette;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "Vly Chat {} · {} · {}",
                platform::version(),
                platform::build_profile(),
                platform::os_label()
            ))
            .size(sizes.tiny)
            .color(palette.faint),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ghost_button(ui, "Reset settings", &app.theme).clicked() {
                app.actions.push(Action::ResetSettings);
            }
            if ghost_button(ui, "About", &app.theme).clicked() {
                app.actions.push(Action::SetScreen(Screen::About));
            }
        });
    });
}
