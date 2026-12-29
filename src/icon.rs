use eframe::egui;

/// Procedurally renders ClipDeck's crisp rounded-square deck icon (RGBA8)
/// so both the window icon and Windows system tray share identical branding
/// with zero bundled image asset files.
pub fn build_rgba(size: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32;
            let v = (y as f32 + 0.5) / size as f32;
            let idx = (y * size + x) * 4;

            let dx = (u - 0.5).abs() - 0.30;
            let dy = (v - 0.5).abs() - 0.30;
            let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - 0.16;
            if dist > 0.012 {
                continue;
            }
            let alpha = (1.0 - ((dist + 0.012) / 0.024).clamp(0.0, 1.0)) * 255.0;
            let mut r = 18.0_f32;
            let mut g = 24.0_f32 + (1.0 - v) * 16.0;
            let mut b = 33.0_f32 + (1.0 - u) * 18.0;

            let in_round = |cx: f32, cy: f32, hw: f32, hh: f32, rad: f32| -> bool {
                let qx = (u - cx).abs() - hw + rad;
                let qy = (v - cy).abs() - hh + rad;
                qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) <= rad
            };

            // Subtle emerald top rim glow
            if dist > -0.045 && dist <= -0.01 {
                r += 12.0;
                g += 55.0;
                b += 42.0;
            }

            if in_round(0.50, 0.23, 0.13, 0.048, 0.045) {
                r = 228.0;
                g = 238.0;
                b = 244.0;
            } else if in_round(0.50, 0.42, 0.24, 0.058, 0.055) {
                r = 16.0;
                g = 205.0;
                b = 148.0;
            } else if in_round(0.50, 0.59, 0.24, 0.058, 0.055) {
                r = 34.0;
                g = 188.0;
                b = 214.0;
            } else if in_round(0.43, 0.76, 0.17, 0.058, 0.055) {
                r = 138.0;
                g = 168.0;
                b = 245.0;
            }

            rgba[idx] = r.clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = alpha.clamp(0.0, 255.0) as u8;
        }
    }
    rgba
}

pub fn app_icon_data() -> egui::IconData {
    egui::IconData {
        rgba: build_rgba(64),
        width: 64,
        height: 64,
    }
}
