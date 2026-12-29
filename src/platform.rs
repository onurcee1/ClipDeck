use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use directories::UserDirs;
use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

/// Loads clean native OS fonts (Windows Segoe UI + Cascadia/Consolas, or Linux equivalents)
/// with crisp Turkish glyph support (`ğüşıöçİ`) instead of egui's coarse fallback font.
pub fn load_system_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let proportional_candidates: &[&str] = &[
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ];
    let mono_candidates: &[&str] = &[
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\consola.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        "/System/Library/Fonts/Menlo.ttc",
    ];

    if let Some(bytes) = first_existing_bytes(proportional_candidates) {
        fonts.font_data.insert(
            "system_ui".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "system_ui".to_owned());
    }

    if let Some(bytes) = first_existing_bytes(mono_candidates) {
        fonts.font_data.insert(
            "system_mono".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "system_mono".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn first_existing_bytes(paths: &[&str]) -> Option<Vec<u8>> {
    for p in paths {
        if let Ok(bytes) = fs::read(p) {
            return Some(bytes);
        }
    }
    None
}

pub fn downloads_dir() -> Option<PathBuf> {
    let user = UserDirs::new()?;
    user.download_dir()
        .map(PathBuf::from)
        .or_else(|| Some(user.home_dir().to_path_buf()))
}

pub fn save_backup_to_downloads(json: &str) -> Result<PathBuf, String> {
    let dir = downloads_dir().ok_or_else(|| "Downloads directory not found".to_string())?;
    let name = format!(
        "clipdeck-backup-{}.json",
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    );
    let path = dir.join(name);
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn save_png_to_downloads(src_path: &PathBuf, suggested_name: &str) -> Result<PathBuf, String> {
    let dir = downloads_dir().ok_or_else(|| "Downloads directory not found".to_string())?;
    let dest = dir.join(suggested_name);
    fs::copy(src_path, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

pub fn find_latest_backup_in_downloads() -> Option<PathBuf> {
    let dir = downloads_dir()?;
    let mut matches: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.starts_with("clipdeck-backup-") && s.ends_with(".json"))
                .unwrap_or(false)
        })
        .collect();
    matches.sort();
    matches.pop()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub enum SystemAction {
    ShowWindow,
    TogglePause,
    Quit,
}

#[cfg(target_os = "windows")]
mod os_impl {
    use super::*;
    use crate::icon;
    use global_hotkey::{
        hotkey::{Code, HotKey, Modifiers},
        GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    };
    use tray_icon::{
        menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem},
        MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };
    use winreg::{
        enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE},
        RegKey,
    };

    const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APP_VAL: &str = "ClipDeck";

    pub struct SystemHooks {
        _tray: Option<TrayIcon>,
        _hotkey_mgr: Option<GlobalHotKeyManager>,
        hotkey_id: Option<u32>,
        pub hotkey_label: String,
        id_show: MenuId,
        id_pause: MenuId,
        id_quit: MenuId,
    }

    impl SystemHooks {
        pub fn new() -> Self {
            let menu = Menu::new();
            let item_show = MenuItem::new("Open ClipDeck", true, None);
            let item_pause = MenuItem::new("Pause / Resume Capture", true, None);
            let item_quit = MenuItem::new("Quit ClipDeck", true, None);
            let id_show = item_show.id().clone();
            let id_pause = item_pause.id().clone();
            let id_quit = item_quit.id().clone();

            let _ = menu.append(&item_show);
            let _ = menu.append(&item_pause);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&item_quit);

            let tray = tray_icon::Icon::from_rgba(icon::build_rgba(32), 32, 32)
                .ok()
                .and_then(|ic| {
                    TrayIconBuilder::new()
                        .with_menu(Box::new(menu))
                        .with_tooltip("ClipDeck — Local Clipboard Manager")
                        .with_icon(ic)
                        .build()
                        .ok()
                });

            let mut hotkey_id = None;
            let mut hotkey_label = String::from("Unavailable");
            let hotkey_mgr = GlobalHotKeyManager::new().ok();
            if let Some(ref mgr) = hotkey_mgr {
                let primary = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyV);
                if mgr.register(primary).is_ok() {
                    hotkey_id = Some(primary.id());
                    hotkey_label = String::from("Ctrl+Shift+V");
                } else {
                    let fallback = HotKey::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyV);
                    if mgr.register(fallback).is_ok() {
                        hotkey_id = Some(fallback.id());
                        hotkey_label = String::from("Alt+Shift+V");
                    }
                }
            }

            Self {
                _tray: tray,
                _hotkey_mgr: hotkey_mgr,
                hotkey_id,
                hotkey_label,
                id_show,
                id_pause,
                id_quit,
            }
        }

        pub fn poll_actions(&self) -> Vec<SystemAction> {
            let mut out = Vec::new();
            while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                if matches!(
                    ev,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    }
                ) {
                    out.push(SystemAction::ShowWindow);
                }
            }
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if ev.id == self.id_show {
                    out.push(SystemAction::ShowWindow);
                } else if ev.id == self.id_pause {
                    out.push(SystemAction::TogglePause);
                } else if ev.id == self.id_quit {
                    out.push(SystemAction::Quit);
                }
            }
            while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
                if ev.state == HotKeyState::Pressed && Some(ev.id) == self.hotkey_id {
                    out.push(SystemAction::ShowWindow);
                }
            }
            out
        }

        pub fn is_autostart_enabled() -> bool {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            hkcu.open_subkey_with_flags(RUN_SUBKEY, KEY_READ)
                .and_then(|k| k.get_value::<String, _>(APP_VAL))
                .is_ok()
        }

        pub fn set_autostart(enabled: bool) -> Result<(), String> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = hkcu
                .open_subkey_with_flags(RUN_SUBKEY, KEY_SET_VALUE)
                .map_err(|e| e.to_string())?;
            if enabled {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                key.set_value(APP_VAL, &format!("\"{}\"", exe.display()))
                    .map_err(|e| e.to_string())?;
            } else {
                let _ = key.delete_value(APP_VAL);
            }
            Ok(())
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod os_impl {
    use super::SystemAction;

    pub struct SystemHooks {
        pub hotkey_label: String,
    }

    impl SystemHooks {
        pub fn new() -> Self {
            Self {
                hotkey_label: String::from("Windows only in v0.2"),
            }
        }

        pub fn poll_actions(&self) -> Vec<SystemAction> {
            Vec::new()
        }

        pub fn is_autostart_enabled() -> bool {
            false
        }

        pub fn set_autostart(_enabled: bool) -> Result<(), String> {
            Err("Auto-start is currently supported on Windows only.".to_string())
        }
    }
}

pub use os_impl::SystemHooks;
