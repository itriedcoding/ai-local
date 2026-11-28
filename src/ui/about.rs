//! About page.

use eframe::egui::{self, Align, FontFamily, Layout, Margin, RichText, Rounding, Stroke};

use super::widgets::{ghost_button, primary_button};
use super::Action;
use crate::app::App;
use crate::platform;
use crate::theme::{Theme, FAMILY_MEDIUM, FAMILY_SEMIBOLD};

const PAGE_WIDTH: f32 = 640.0;

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    let full = ui.available_width();
    let width = PAGE_WIDTH.min((full - 48.0).max(320.0));
    let pad = ((full - width) * 0.5).max(10.0);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(30.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.vertical(|ui| {
                ui.set_width(width);

                ui.label(
                    RichText::new("Vly Chat")
                        .size(sizes.heading * 1.15)
                        .family(FontFamily::Name(FAMILY_SEMIBOLD.into()))
                        .color(palette.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!("Version {} · {}", platform::version(), platform::target_arch()))
                        .size(sizes.small)
                        .color(palette.muted),
                );
                ui.add_space(14.0);
                ui.label(
                    RichText::new(
                        "A private desktop client for the Vly AI Gateway. Native Rust, no browser engine, \
                         no account, no telemetry. Your conversations stay on this PC and are sent to the \
                         gateway only as the context of a request you start.",
                    )
                    .size(sizes.base)
                    .color(palette.muted),
                );
                ui.add_space(18.0);

                details_card(app, ui);
                ui.add_space(12.0);
                privacy_card(app, ui);
                ui.add_space(12.0);
                credits_card(app, ui);
                ui.add_space(18.0);

                ui.horizontal(|ui| {
                    if primary_button(ui, "Open vly.ai", &app.theme, true).clicked() {
                        app.actions.push(Action::OpenUrl("https://vly.ai".into()));
                    }
                    if ghost_button(ui, "Source on GitHub", &app.theme).clicked() {
                        app.actions
                            .push(Action::OpenUrl("https://github.com/itriedcoding/ai-local".into()));
                    }
                });
                ui.add_space(30.0);
            });
        });
    });
}

fn card(theme: &Theme, ui: &mut egui::Ui, title: &str, rows: &[(&str, String)]) {
    let palette = theme.palette;
    let sizes = theme.sizes;
    egui::Frame::none()
        .fill(palette.panel)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(12.0_f32))
        .inner_margin(Margin::symmetric(16.0_f32, 14.0_f32))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .size(sizes.tiny)
                    .family(FontFamily::Name(FAMILY_MEDIUM.into()))
                    .color(palette.muted),
            );
            ui.add_space(8.0);
            for (key, value) in rows {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(120.0, 18.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(*key)
                                    .size(sizes.small)
                                    .color(palette.faint),
                            );
                        },
                    );
                    ui.label(
                        RichText::new(value)
                            .size(sizes.small)
                            .color(palette.text)
                            .family(FontFamily::Monospace),
                    );
                });
                ui.add_space(2.0);
            }
        });
}

fn details_card(app: &App, ui: &mut egui::Ui) {
    let uptime = app.uptime().as_secs();
    card(
        &app.theme,
        ui,
        "BUILD",
        &[
            ("Version", platform::version().to_string()),
            ("Profile", platform::build_profile().to_string()),
            ("Platform", format!("{} {}", platform::os_label(), platform::target_arch())),
            ("Gateway", platform::gateway_url()),
            ("Data folder", app.store_root().display().to_string()),
            (
                "Session",
                format!("{}h {}m", uptime / 3600, (uptime % 3600) / 60),
            ),
        ],
    );
}

fn privacy_card(app: &App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    egui::Frame::none()
        .fill(palette.panel)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(12.0_f32))
        .inner_margin(Margin::symmetric(16.0_f32, 14.0_f32))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("PRIVACY")
                    .size(sizes.tiny)
                    .family(FontFamily::Name(FAMILY_MEDIUM.into()))
                    .color(palette.muted),
            );
            ui.add_space(8.0);
            for line in [
                "• The API key lives in Windows Credential Manager (per-user, DPAPI-encrypted).",
                "• Conversations, settings and search are local JSON files you can inspect or delete.",
                "• File access happens only when you attach a file; nothing is scanned in the background.",
                "• No analytics, crash reporting or update pings are sent from this app.",
                "• A request contains only the system prompt and the messages needed for that turn.",
            ] {
                ui.label(RichText::new(line).size(sizes.small).color(palette.muted));
                ui.add_space(2.0);
            }
        });
}

fn credits_card(app: &App, ui: &mut egui::Ui) {
    let palette = app.theme.palette;
    let sizes = app.theme.sizes;
    egui::Frame::none()
        .fill(palette.panel)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(12.0_f32))
        .inner_margin(Margin::symmetric(16.0_f32, 14.0_f32))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("CREDITS")
                    .size(sizes.tiny)
                    .family(FontFamily::Name(FAMILY_MEDIUM.into()))
                    .color(palette.muted),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new("Built with Rust, egui and rustls. IBM Plex typefaces by IBM, licensed under the OFL.")
                    .size(sizes.small)
                    .color(palette.muted),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new("Vly Chat is an independent client for the Vly AI Gateway.")
                    .size(sizes.small)
                    .color(palette.faint),
            );
        });
}
