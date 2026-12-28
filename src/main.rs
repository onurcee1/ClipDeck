#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod model;
mod secrets;
mod store;
mod ui_theme;

use eframe::egui;

fn build_app_icon() -> egui::IconData {
    let size: usize = 64;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32;
            let v = (y as f32 + 0.5) / size as f32;
            let idx = (y * size + x) * 4;

            // Rounded-square dark slate base
            let dx = (u - 0.5).abs() - 0.30;
            let dy = (v - 0.5).abs() - 0.30;
            let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - 0.16;
            if dist > 0.01 {
                continue;
            }
            let alpha = (1.0 - ((dist + 0.01) / 0.02).clamp(0.0, 1.0)) * 255.0;
            let mut r = 20.0_f32;
            let mut g = 26.0_f32 + (1.0 - v) * 14.0;
            let mut b = 34.0_f32 + (1.0 - u) * 16.0;

            // Crisp stacked clipboard deck cards (emerald + cyan + off-white)
            let in_rect = |cx: f32, cy: f32, hw: f32, hh: f32| {
                (u - cx).abs() <= hw && (v - cy).abs() <= hh
            };
            if in_rect(0.50, 0.25, 0.12, 0.045) {
                r = 226.0; g = 236.0; b = 240.0;
            } else if in_rect(0.50, 0.42, 0.22, 0.055) {
                r = 16.0; g = 205.0; b = 148.0;
            } else if in_rect(0.50, 0.58, 0.22, 0.055) {
                r = 34.0; g = 188.0; b = 214.0;
            } else if in_rect(0.44, 0.74, 0.16, 0.055) {
                r = 138.0; g = 168.0; b = 245.0;
            }

            rgba[idx] = r.clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = alpha.clamp(0.0, 255.0) as u8;
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ClipDeck — Local Clipboard Manager & Secret Shield")
            .with_inner_size([920.0, 620.0])
            .with_min_inner_size([680.0, 460.0])
            .with_icon(build_app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "ClipDeck",
        options,
        Box::new(|cc| Ok(Box::new(app::ClipDeckApp::new(cc)))),
    )
}
