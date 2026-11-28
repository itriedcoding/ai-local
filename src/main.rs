//! Vly Chat — a native Windows desktop client for the Vly AI Gateway.
//!
//! Everything runs locally: conversations live in `%APPDATA%\VlyChat`, the API
//! key lives in Windows Credential Manager, and the only network traffic is the
//! request you ask for.

// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod app;
mod app_loop;
mod files;
mod icon;
mod model;
mod platform;
mod secrets;
mod storage;
mod theme;
mod ui;
mod util;
mod worker;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Vly Chat")
            .with_inner_size([1200.0, 820.0])
            .with_min_inner_size([760.0, 520.0])
            .with_icon(icon::app_icon()),
        centered: true,
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "Vly Chat",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
