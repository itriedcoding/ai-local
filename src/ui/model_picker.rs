//! Searchable model selector.

use eframe::egui::{self, Align, FontFamily, Layout, Margin, RichText, Rounding, Stroke, Vec2};

use super::widgets::{ghost_button, icon_button, pill, Icon};
use super::Action;
use crate::app::{App, ConnStatus};
use crate::theme::{FAMILY_MEDIUM, FAMILY_SEMIBOLD};

pub fn show(app: &mut App, ctx: &egui::Context) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    let screen = ctx.screen_rect();

    egui::Area::new(egui::Id::new("model-picker-dim"))
        .order(egui::Order::Background)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ctx, |ui| {
            ui.painter()
                .rect_filled(screen, Rounding::ZERO, egui::Color32::from_black_alpha(90));
            // Close when the backdrop is clicked.
            let response = ui.interact(screen, egui::Id::new("model-picker-backdrop"), egui::Sense::click());
            if response.clicked() {
                app.view.model_picker_open = false;
            }
        });

    let mut close = false;
    let mut selected: Option<String> = None;

    egui::Window::new("Models")
        .id(egui::Id::new("model-picker"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(palette.panel)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .rounding(Rounding::same(14.0_f32))
                .inner_margin(Margin::symmetric(14.0_f32, 12.0_f32)),
        )
        .show(ctx, |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Select a model")
                        .size(sizes.base)
                        .family(FontFamily::Name(FAMILY_SEMIBOLD.into()))
                        .color(palette.text),
                );
                ui.label(
                    RichText::new(format!("{} available", app.api.models.len()))
                        .size(sizes.tiny)
                        .color(palette.faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, &app.theme, "Close").clicked() {
                        close = true;
                    }
                    if icon_button(ui, Icon::Refresh, &app.theme, "Refresh models").clicked() {
                        app.actions.push(Action::RefreshModels);
                    }
                });
            });
            ui.add_space(8.0);

            let search = ui.add(
                egui::TextEdit::singleline(&mut app.view.model_query)
                    .hint_text("Search by name, provider or id")
                    .desired_width(ui.available_width())
                    .font(egui::FontId::proportional(sizes.small)),
            );
            if !search.has_focus() && app.view.model_query.is_empty() {
                search.request_focus();
            }
            ui.add_space(8.0);

            if app.api.loading_models {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new("Loading models from the gateway…")
                            .size(sizes.small)
                            .color(palette.muted),
                    );
                });
            }
            if !app.api.detail.is_empty() && app.api.status == ConnStatus::Failed {
                ui.label(
                    RichText::new(&app.api.detail)
                        .size(sizes.small)
                        .color(palette.danger),
                );
                ui.add_space(4.0);
                if ghost_button(ui, "Try again", &app.theme).clicked() {
                    app.actions.push(Action::RefreshModels);
                }
            }
            if app.api.status == ConnStatus::NoKey {
                ui.label(
                    RichText::new("Add your Vly API key in Settings to load the model list.")
                        .size(sizes.small)
                        .color(palette.warning),
                );
            }

            let query = app.view.model_query.clone();
            let active = app.active_model_id();
            egui::ScrollArea::vertical()
                .max_height(380.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut shown = 0;
                    for model in &app.api.models {
                        if !model.matches(&query) {
                            continue;
                        }
                        shown += 1;
                        let is_active = active.as_deref() == Some(model.id.as_str());
                        let response = egui::Frame::none()
                            .fill(if is_active { palette.elevated } else { egui::Color32::TRANSPARENT })
                            .rounding(Rounding::same(8.0_f32))
                            .inner_margin(Margin::symmetric(10.0_f32, 7.0_f32))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(model.label())
                                                .size(sizes.small)
                                                .family(FontFamily::Name(FAMILY_MEDIUM.into()))
                                                .color(palette.text),
                                        );
                                        let mut meta = vec![model.provider_label(), model.id.clone()];
                                        if let Some(cx) = model.context_label() {
                                            meta.insert(1, cx);
                                        }
                                        ui.label(
                                            RichText::new(meta.join(" · "))
                                                .size(sizes.tiny)
                                                .color(palette.faint),
                                        );
                                        if let Some(description) = &model.description {
                                            ui.label(
                                                RichText::new(truncate(description, 110))
                                                    .size(sizes.tiny)
                                                    .color(palette.muted),
                                            );
                                        }
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if is_active {
                                            let (rect, _) = ui.allocate_exact_size(
                                                Vec2::splat(14.0),
                                                egui::Sense::hover(),
                                            );
                                            super::widgets::paint_icon(
                                                ui.painter(),
                                                rect,
                                                Icon::Check,
                                                palette.success,
                                                1.6,
                                            );
                                        }
                                        for tag in model.tags.iter().take(2) {
                                            pill(ui, tag, &app.theme);
                                        }
                                    });
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if response.clicked() {
                            selected = Some(model.id.clone());
                        }
                        ui.add_space(2.0);
                    }
                    if shown == 0 && !app.api.loading_models && app.api.models.is_empty() {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("No models loaded yet.")
                                .size(sizes.small)
                                .color(palette.faint),
                        );
                    } else if shown == 0 {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("No models match that search.")
                                .size(sizes.small)
                                .color(palette.faint),
                        );
                    }
                });
        });

    if let Some(id) = selected {
        app.actions.push(Action::SelectModel(id));
        close = true;
    }
    if close {
        app.view.model_picker_open = false;
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(max.saturating_sub(1)).collect::<String>())
    }
}
