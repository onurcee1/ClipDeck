#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod icon;
mod model;
mod platform;
mod secrets;
mod store;
mod syntax;
mod transforms;
mod ui_theme;
mod win_integration;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ClipDeck — Local Clipboard Manager & Secret Shield")
            .with_inner_size([1020.0, 680.0])
            .with_min_inner_size([720.0, 480.0])
            .with_icon(icon::app_icon_data()),
        ..Default::default()
    };

    eframe::run_native(
        "ClipDeck",
        options,
        Box::new(|cc| Ok(Box::new(app::ClipDeckApp::new(cc)))),
    )
}
