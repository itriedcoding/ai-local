//! In-app file browser. Gives the model access to a file only after the user
//! explicitly clicks it here (or drags it onto the composer).

use eframe::egui::{self, Align, FontFamily, Layout, Margin, RichText, Rounding, Stroke, Vec2};

use super::widgets::{ghost_button, icon_button, paint_icon, Icon};
use super::Action;
use crate::app::App;
use crate::files;
use crate::theme::FAMILY_MEDIUM;
use crate::util;

pub fn show(app: &mut App, ctx: &egui::Context) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    let mut actions: Vec<Action> = Vec::new();
    let mut close = false;

    let Some(browser) = &app.view.file_browser else {
        return;
    };

    egui::Window::new("Attach a file")
        .id(egui::Id::new("file-picker"))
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
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Attach a file")
                        .size(sizes.base)
                        .family(FontFamily::Name(FAMILY_MEDIUM.into()))
                        .color(palette.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, &app.theme, "Close").clicked() {
                        close = true;
                    }
                    if icon_button(ui, Icon::Up, &app.theme, "Parent folder").clicked() {
                        actions.push(Action::BrowseUp);
                    }
                    if ghost_button(ui, "Home", &app.theme).clicked() {
                        actions.push(Action::BrowseDir(files::home_dir()));
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(browser.dir.display().to_string())
                    .size(sizes.tiny)
                    .family(FontFamily::Monospace)
                    .color(palette.faint),
            );
            ui.add_space(6.0);

            if let Some(error) = &browser.error {
                ui.label(RichText::new(error).size(sizes.small).color(palette.danger));
                ui.add_space(4.0);
            }

            egui::ScrollArea::vertical()
                .max_height(360.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for entry in &browser.entries {
                        let response = ui
                            .horizontal(|ui| {
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                                paint_icon(
                                    ui.painter(),
                                    rect,
                                    if entry.is_dir { Icon::Folder } else { Icon::File },
                                    palette.muted,
                                    1.3,
                                );
                                ui.label(
                                    RichText::new(&entry.name)
                                        .size(sizes.small)
                                        .color(if entry.is_dir { palette.text } else { palette.muted }),
                                );
                                if !entry.is_dir {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(util::human_bytes(entry.size))
                                                .size(sizes.tiny)
                                                .color(palette.faint),
                                        );
                                    });
                                }
                            })
                            .response;
                        let response = response.interact(egui::Sense::click());
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            let rect = response.rect.expand2(egui::vec2(4.0, 1.0));
                            ui.painter()
                                .rect_filled(rect, Rounding::same(6.0_f32), palette.hover);
                        }
                        if response.clicked() {
                            if entry.is_dir {
                                actions.push(Action::BrowseDir(entry.path.clone()));
                            } else {
                                actions.push(Action::AttachFile(entry.path.clone()));
                                close = true;
                            }
                        }
                    }
                    if browser.entries.is_empty() && browser.error.is_none() {
                        ui.label(
                            RichText::new("This folder is empty.")
                                .size(sizes.small)
                                .color(palette.faint),
                        );
                    }
                });

            ui.add_space(6.0);
            ui.label(
                RichText::new("Text files up to 192 KB. The file is only read when you attach it.")
                    .size(sizes.tiny)
                    .color(palette.faint),
            );
        });

    app.actions.extend(actions);
    if close {
        app.view.file_browser = None;
    }
}
