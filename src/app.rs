use std::collections::{HashMap, HashSet};
use std::fs;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use arboard::{Clipboard, ImageData};
use chrono::Utc;
use eframe::egui::{
    self, Color32, CornerRadius, Margin, RichText, Stroke, TextureHandle, TextureOptions,
};

use crate::model::{self, ClipCategory, ClipEntry, Language, ThemeMode};
use crate::platform::{self, SystemAction, SystemHooks};
use crate::secrets;
use crate::store::ClipStore;
use crate::syntax;
use crate::transforms;
use crate::ui_theme::{self, Palette};
use crate::win_integration::{self, ForegroundTracker};

pub struct ClipDeckApp {
    store: ClipStore,
    clipboard: Option<Clipboard>,
    hooks: SystemHooks,
    fg_tracker: ForegroundTracker,
    last_clip_seq: Option<u32>,
    last_text_hash: Option<String>,
    last_img_hash: Option<String>,
    last_poll: Instant,
    paused: bool,
    force_quit: bool,
    skipped_private_count: u64,
    search: String,
    active_category: ClipCategory,
    selected_id: Option<String>,
    reveal_secret_id: Option<String>,
    editing_id: Option<String>,
    edit_buffer: String,
    blacklist_input: String,
    show_settings: bool,
    show_transforms: bool,
    status_toast: Option<(String, Instant)>,
    focus_search: bool,
    scroll_to_selected: bool,
    texture_cache: HashMap<String, TextureHandle>,
    ocr_tx: Sender<(String, Result<String, String>)>,
    ocr_rx: Receiver<(String, Result<String, String>)>,
    ocr_pending: HashSet<String>,
}

impl ClipDeckApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        platform::load_system_fonts(&cc.egui_ctx);
        let mut store = ClipStore::load();
        store.settings.autostart = SystemHooks::is_autostart_enabled();
        ui_theme::apply_theme(&cc.egui_ctx, store.settings.theme);

        let hooks = SystemHooks::new();
        let mut clipboard = Clipboard::new().ok();
        let last_clip_seq = win_integration::clipboard_sequence();
        let last_text_hash = clipboard
            .as_mut()
            .and_then(|cb| cb.get_text().ok())
            .filter(|t| !t.trim().is_empty())
            .map(|t| model::content_hash(&t));
        let last_img_hash = clipboard
            .as_mut()
            .and_then(|cb| cb.get_image().ok())
            .map(|img| model::bytes_hash(&img.bytes));

        let selected_id = store.entries.first().map(|e| e.id.clone());
        let (ocr_tx, ocr_rx) = mpsc::channel();

        Self {
            store,
            clipboard,
            hooks,
            fg_tracker: ForegroundTracker::new(),
            last_clip_seq,
            last_text_hash,
            last_img_hash,
            last_poll: Instant::now() - Duration::from_secs(1),
            paused: false,
            force_quit: false,
            skipped_private_count: 0,
            search: String::new(),
            active_category: ClipCategory::All,
            selected_id,
            reveal_secret_id: None,
            editing_id: None,
            edit_buffer: String::new(),
            blacklist_input: String::new(),
            show_settings: false,
            show_transforms: false,
            status_toast: None,
            focus_search: false,
            scroll_to_selected: false,
            texture_cache: HashMap::new(),
            ocr_tx,
            ocr_rx,
            ocr_pending: HashSet::new(),
        }
    }

    fn tr(&self, en: &'static str, tr_text: &'static str) -> &'static str {
        match self.store.settings.language {
            Language::En => en,
            Language::Tr => tr_text,
        }
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), Instant::now()));
    }

    fn persist(&mut self) {
        if let Err(err) = self.store.save() {
            self.toast(format!("Save error: {err}"));
        }
    }

    fn hide_window(&self, ctx: &egui::Context) {
        if self.store.settings.close_to_tray && cfg!(target_os = "windows") {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
    }

    fn trigger_ocr(&mut self, entry_id: String, file_name: String, announce: bool) {
        if !win_integration::is_windows_supported() {
            if announce {
                let msg = self.tr(
                    "Local OCR requires Windows 10/11.",
                    "Yerel OCR şimdilik sadece Windows 10/11 destekliyor.",
                );
                self.toast(msg);
            }
            return;
        }
        if self.ocr_pending.contains(&entry_id) {
            return;
        }
        let Some(path) = ClipStore::image_full_path(&file_name) else {
            return;
        };
        let tx = self.ocr_tx.clone();
        self.ocr_pending.insert(entry_id.clone());
        if announce {
            let msg = self.tr("Reading text from image…", "Görselden metin okunuyor…");
            self.toast(msg);
        }
        thread::spawn(move || {
            let res = fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|bytes| win_integration::run_ocr_on_png(&bytes));
            let _ = tx.send((entry_id, res));
        });
    }

    fn poll_ocr_results(&mut self) {
        while let Ok((entry_id, res)) = self.ocr_rx.try_recv() {
            self.ocr_pending.remove(&entry_id);
            match res {
                Ok(text) => {
                    let has_text = !text.trim().is_empty();
                    if self.store.set_image_ocr_text(&entry_id, text) {
                        self.persist();
                        if has_text {
                            let msg = self.tr(
                                "OCR text ready (searchable).",
                                "OCR metni hazır (aranabilir).",
                            );
                            self.toast(msg);
                        } else {
                            let msg = self.tr(
                                "No readable text found in image.",
                                "Görselde okunabilir metin bulunamadı.",
                            );
                            self.toast(msg);
                        }
                    }
                }
                Err(err) => {
                    self.toast(format!("OCR: {err}"));
                }
            }
        }
    }

    fn poll_system_hooks(&mut self, ctx: &egui::Context) {
        for action in self.hooks.poll_actions() {
            match action {
                SystemAction::ShowWindow => {
                    self.fg_tracker.update();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.focus_search = true;
                }
                SystemAction::TogglePause => {
                    self.paused = !self.paused;
                    let msg = if self.paused {
                        self.tr("Capture paused.", "Yakalama duraklatıldı.")
                    } else {
                        self.tr("Capture resumed.", "Yakalama devam ediyor.")
                    };
                    self.toast(msg);
                }
                SystemAction::Quit => {
                    self.force_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn check_privacy_block(&mut self) -> bool {
        if !win_integration::is_windows_supported() {
            return false;
        }
        let info = win_integration::inspect_clipboard_privacy();
        if self.store.settings.honor_clipboard_privacy && info.excluded_by_format {
            self.skipped_private_count = self.skipped_private_count.saturating_add(1);
            let msg = self.tr(
                "Skipped private clipboard item (Win+V opt-out).",
                "Özel pano verisi atlandı (uygulama gizlilik bayrağı).",
            );
            self.toast(msg);
            return true;
        }
        if let Some(ref exe) = info.owner_exe {
            if model::is_blacklisted_process(exe, &self.store.settings.blacklist_apps) {
                self.skipped_private_count = self.skipped_private_count.saturating_add(1);
                let msg = match self.store.settings.language {
                    Language::En => format!("Blocked capture from {exe}"),
                    Language::Tr => format!("{exe} kaynağından kopya engellendi"),
                };
                self.toast(msg);
                return true;
            }
        }
        false
    }

    fn poll_clipboard(&mut self) {
        if self.paused || self.last_poll.elapsed() < Duration::from_millis(350) {
            return;
        }
        self.last_poll = Instant::now();

        // Windows fast-path: skip reading clipboard entirely when sequence number is unchanged
        if let Some(seq) = win_integration::clipboard_sequence() {
            if self.last_clip_seq == Some(seq) {
                return;
            }
            self.last_clip_seq = Some(seq);
        }

        if self.clipboard.is_none() {
            self.clipboard = Clipboard::new().ok();
        }
        let Some(cb) = self.clipboard.as_mut() else {
            return;
        };

        // Check text first
        if let Ok(text) = cb.get_text() {
            if !text.trim().is_empty() {
                let hash = model::content_hash(&text);
                if self.last_text_hash.as_deref() != Some(hash.as_str()) {
                    self.last_text_hash = Some(hash);
                    if self.check_privacy_block() {
                        return;
                    }
                    if self.store.push_clip(text, Utc::now()) {
                        if self.selected_id.is_none() {
                            self.selected_id = self.store.entries.first().map(|e| e.id.clone());
                        }
                        self.persist();
                    }
                    return;
                }
            }
        }

        // Check screenshot / RGBA image clipboard when enabled
        if self.store.settings.capture_images {
            if let Ok(img) = cb.get_image() {
                let hash = model::bytes_hash(&img.bytes);
                if self.last_img_hash.as_deref() != Some(hash.as_str()) {
                    self.last_img_hash = Some(hash);
                    if self.check_privacy_block() {
                        return;
                    }
                    match self
                        .store
                        .push_image_clip(&img.bytes, img.width, img.height, Utc::now())
                    {
                        Ok(Some((entry_id, fname, is_new))) => {
                            if self.selected_id.is_none() {
                                self.selected_id = self.store.entries.first().map(|e| e.id.clone());
                            }
                            self.persist();
                            if is_new
                                && self.store.settings.auto_ocr_images
                                && win_integration::is_windows_supported()
                            {
                                self.trigger_ocr(entry_id, fname, false);
                            }
                        }
                        Ok(None) => {}
                        Err(err) => {
                            self.toast(format!("Image save error: {err}"));
                        }
                    }
                }
            }
        }
    }

    fn write_clipboard_text(&mut self, text: &str, ok_msg: &str) -> bool {
        if self.clipboard.is_none() {
            self.clipboard = Clipboard::new().ok();
        }
        if let Some(cb) = self.clipboard.as_mut() {
            if cb.set_text(text.to_string()).is_ok() {
                self.last_text_hash = Some(model::content_hash(text));
                self.last_clip_seq = win_integration::clipboard_sequence();
                self.toast(ok_msg);
                return true;
            }
        }
        let err = self.tr("Clipboard unavailable", "Panoya erişilemedi");
        self.toast(err);
        false
    }

    fn write_clipboard_image(&mut self, file_name: &str) -> bool {
        let Some(path) = ClipStore::image_full_path(file_name) else {
            return false;
        };
        let Ok(bytes) = fs::read(path) else {
            let msg = self.tr("Image file missing.", "Görsel dosyası bulunamadı.");
            self.toast(msg);
            return false;
        };
        let Ok(decoded) = image::load_from_memory(&bytes) else {
            let msg = self.tr("Could not decode PNG.", "PNG okunamadı.");
            self.toast(msg);
            return false;
        };
        let rgba = decoded.to_rgba8();
        let (w, h) = rgba.dimensions();
        let raw = rgba.into_raw();
        let hash = model::bytes_hash(&raw);
        if self.clipboard.is_none() {
            self.clipboard = Clipboard::new().ok();
        }
        if let Some(cb) = self.clipboard.as_mut() {
            let img = ImageData {
                width: w as usize,
                height: h as usize,
                bytes: std::borrow::Cow::Owned(raw),
            };
            if cb.set_image(img).is_ok() {
                self.last_img_hash = Some(hash);
                self.last_clip_seq = win_integration::clipboard_sequence();
                let msg = self.tr("Image copied to clipboard.", "Görsel panoya kopyalandı.");
                self.toast(msg);
                return true;
            }
        }
        let err = self.tr("Could not copy image.", "Görsel kopyalanamadı.");
        self.toast(err);
        false
    }

    fn paste_entry(&mut self, ctx: &egui::Context, entry: &ClipEntry, raw_mode: bool) {
        let ok = if let Some(ref img) = entry.image {
            self.write_clipboard_image(&img.file_name)
        } else if !raw_mode
            && !entry.secret_kinds.is_empty()
            && self.store.settings.auto_mask_preview
        {
            let masked = secrets::mask_text(&entry.content).masked;
            let msg = self.tr(
                "Safe masked text copied!",
                "Güvenli maskeli metin kopyalandı!",
            );
            self.write_clipboard_text(&masked, msg)
        } else {
            let msg = self.tr("Copied to clipboard.", "Panoya kopyalandı.");
            self.write_clipboard_text(&entry.content, msg)
        };

        if ok
            && self.store.settings.auto_paste_on_enter
            && win_integration::is_windows_supported()
            && self.fg_tracker.has_target()
        {
            self.hide_window(ctx);
            self.fg_tracker.paste_to_last(raw_mode);
        }
    }

    fn load_texture(&mut self, ctx: &egui::Context, file_name: &str) -> Option<TextureHandle> {
        if let Some(existing) = self.texture_cache.get(file_name) {
            return Some(existing.clone());
        }
        let path = ClipStore::image_full_path(file_name)?;
        let bytes = fs::read(path).ok()?;
        let decoded = image::load_from_memory(&bytes).ok()?;
        let rgba = decoded.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let handle = ctx.load_texture(file_name, color_img, TextureOptions::LINEAR);
        self.texture_cache
            .insert(file_name.to_string(), handle.clone());
        Some(handle)
    }

    fn category_label(&self, cat: ClipCategory) -> &'static str {
        match cat {
            ClipCategory::All => self.tr("All", "Tümü"),
            ClipCategory::Pinned => self.tr("Pinned", "Sabit"),
            ClipCategory::Code => self.tr("Code", "Kod"),
            ClipCategory::Link => self.tr("Links", "Link"),
            ClipCategory::Image => self.tr("Images", "Görsel"),
            ClipCategory::Secret => self.tr("Secrets", "Gizli"),
            ClipCategory::Text => self.tr("Text", "Metin"),
        }
    }

    fn badge_color(cat: ClipCategory, pal: &Palette) -> (Color32, Color32) {
        match cat {
            ClipCategory::Secret => (pal.danger_soft, pal.danger),
            ClipCategory::Code => (pal.accent_soft, pal.accent_text),
            ClipCategory::Link => (
                Color32::from_rgba_unmultiplied(59, 130, 246, 30),
                pal.link_color,
            ),
            ClipCategory::Image => (pal.image_soft, pal.image_color),
            ClipCategory::Pinned => (pal.warn_soft, pal.warn),
            _ => (
                Color32::from_rgba_unmultiplied(148, 163, 184, 28),
                pal.text_muted,
            ),
        }
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        let typing_in_input = ctx.wants_keyboard_input();

        if ctx.input(|i| {
            (i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::K)) && i.modifiers.command
        }) {
            self.focus_search = true;
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.editing_id.is_some() {
                self.editing_id = None;
            } else if !self.search.is_empty() {
                self.search.clear();
            } else if self.show_settings {
                self.show_settings = false;
            } else if self.store.settings.close_to_tray && cfg!(target_os = "windows") {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            return;
        }

        if self.editing_id.is_some() || self.show_settings {
            return;
        }

        let visible_ids: Vec<String> = self
            .store
            .filtered(self.active_category, &self.search)
            .into_iter()
            .map(|e| e.id.clone())
            .collect();

        if visible_ids.is_empty() {
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            let next = match self
                .selected_id
                .as_deref()
                .and_then(|id| visible_ids.iter().position(|x| x == id))
            {
                Some(idx) => (idx + 1) % visible_ids.len(),
                None => 0,
            };
            self.selected_id = Some(visible_ids[next].clone());
            self.scroll_to_selected = true;
        } else if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            let prev = match self
                .selected_id
                .as_deref()
                .and_then(|id| visible_ids.iter().position(|x| x == id))
            {
                Some(idx) => (idx + visible_ids.len() - 1) % visible_ids.len(),
                None => visible_ids.len() - 1,
            };
            self.selected_id = Some(visible_ids[prev].clone());
            self.scroll_to_selected = true;
        } else if ctx.input(|i| i.key_pressed(egui::Key::P) && i.modifiers.command) {
            if let Some(id) = self.selected_id.clone() {
                self.store.toggle_pin(&id);
                self.persist();
            }
        } else if !typing_in_input && ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            if let Some(id) = self.selected_id.clone() {
                if let Some(removed_img) = self.store.delete_entry(&id) {
                    self.texture_cache.remove(&removed_img);
                }
                self.selected_id = self.store.entries.first().map(|e| e.id.clone());
                self.persist();
                let msg = self.tr("Clip deleted.", "Kayıt silindi.");
                self.toast(msg);
            }
        } else if !typing_in_input && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            let shift = ctx.input(|i| i.modifiers.shift);
            if let Some(entry) = self
                .selected_id
                .as_deref()
                .and_then(|id| self.store.entries.iter().find(|e| e.id == id))
                .cloned()
            {
                self.paste_entry(ctx, &entry, shift);
            }
        }
    }

    fn render_top_bar(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.panel)
                    .inner_margin(Margin::symmetric(16, 12))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(pal.accent_soft)
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(7, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("CD")
                                    .size(12.0)
                                    .strong()
                                    .color(pal.accent_text),
                            );
                        });
                    ui.label(
                        RichText::new("ClipDeck")
                            .size(16.5)
                            .strong()
                            .color(pal.text),
                    );

                    let status_text = if self.paused {
                        self.tr("PAUSED", "DURDU")
                    } else {
                        self.tr("LIVE", "CANLI")
                    };
                    let (sbg, sfg) = if self.paused {
                        (pal.warn_soft, pal.warn)
                    } else {
                        (pal.accent_soft, pal.accent_text)
                    };
                    egui::Frame::new()
                        .fill(sbg)
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(status_text).size(9.5).strong().color(sfg));
                        });

                    if cfg!(target_os = "windows") && !self.hooks.hotkey_label.is_empty() {
                        ui.label(
                            RichText::new(&self.hooks.hotkey_label)
                                .size(10.5)
                                .color(pal.text_subtle),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let gear_label = if self.show_settings {
                            self.tr("Done", "Kapat")
                        } else {
                            self.tr("Settings", "Ayarlar")
                        };
                        if ui.button(gear_label).clicked() {
                            self.show_settings = !self.show_settings;
                            self.editing_id = None;
                        }

                        let lang_label = match self.store.settings.language {
                            Language::En => "TR",
                            Language::Tr => "EN",
                        };
                        if ui.button(lang_label).clicked() {
                            self.store.settings.language = match self.store.settings.language {
                                Language::En => Language::Tr,
                                Language::Tr => Language::En,
                            };
                            self.persist();
                        }

                        let theme_label = match self.store.settings.theme {
                            ThemeMode::System => self.tr("System", "Sistem"),
                            ThemeMode::Light => self.tr("Light", "Açık"),
                            ThemeMode::Dark => self.tr("Dark", "Koyu"),
                        };
                        if ui.button(theme_label).clicked() {
                            self.store.settings.theme = match self.store.settings.theme {
                                ThemeMode::System => ThemeMode::Light,
                                ThemeMode::Light => ThemeMode::Dark,
                                ThemeMode::Dark => ThemeMode::System,
                            };
                            self.persist();
                        }

                        let pause_label = if self.paused {
                            self.tr("Resume", "Devam")
                        } else {
                            self.tr("Pause", "Durdur")
                        };
                        if ui.button(pause_label).clicked() {
                            self.paused = !self.paused;
                        }
                    });
                });

                ui.add_space(10.0);
                let search_hint = self.tr(
                    "Search text, code, links, screenshot OCR…  (Ctrl+F)",
                    "Metin, kod, link, ekran görüntüsü OCR ara…  (Ctrl+F)",
                );
                let search_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(search_hint)
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(11, 7)),
                );
                if self.focus_search {
                    search_resp.request_focus();
                    self.focus_search = false;
                }

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    let cats = [
                        ClipCategory::All,
                        ClipCategory::Pinned,
                        ClipCategory::Code,
                        ClipCategory::Link,
                        ClipCategory::Image,
                        ClipCategory::Secret,
                        ClipCategory::Text,
                    ];
                    for cat in cats {
                        let selected = self.active_category == cat;
                        let count = self.store.filtered(cat, "").len();
                        let label = if count > 0 || cat == ClipCategory::All {
                            format!("{} {count}", self.category_label(cat))
                        } else {
                            self.category_label(cat).to_string()
                        };
                        let btn = egui::Button::new(
                            RichText::new(label).size(11.5).strong().color(if selected {
                                pal.accent_text
                            } else {
                                pal.text_muted
                            }),
                        )
                        .fill(if selected { pal.accent_soft } else { pal.card })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if selected {
                                pal.border_accent
                            } else {
                                pal.border
                            },
                        ))
                        .corner_radius(CornerRadius::same(14));
                        if ui.add(btn).clicked() {
                            self.active_category = cat;
                        }
                    }
                });
            });
    }

    fn render_list_panel(&mut self, ctx: &egui::Context, pal: &Palette) {
        let now = Utc::now();
        let items: Vec<ClipEntry> = self
            .store
            .filtered(self.active_category, &self.search)
            .into_iter()
            .cloned()
            .collect();

        let mut clicked_id: Option<String> = None;
        let mut quick_paste_entry: Option<ClipEntry> = None;

        let mut thumbs: HashMap<String, TextureHandle> = HashMap::new();
        for entry in &items {
            if let Some(ref img) = entry.image {
                if let Some(tex) = self.load_texture(ctx, &img.file_name) {
                    thumbs.insert(img.file_name.clone(), tex);
                }
            }
        }

        let scroll_flag = self.scroll_to_selected;
        self.scroll_to_selected = false;

        egui::SidePanel::left("clip_list")
            .resizable(true)
            .default_width(355.0)
            .min_width(260.0)
            .max_width(540.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg)
                    .inner_margin(Margin::same(11))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                if items.is_empty() {
                    ui.add_space(54.0);
                    ui.vertical_centered(|ui| {
                        let empty_msg = self.tr(
                            "No clips yet.\nCopy text or take a screenshot (Win+Shift+S).",
                            "Henüz kayıt yok.\nMetin kopyala veya ekran görüntüsü al (Win+Shift+S).",
                        );
                        ui.label(RichText::new(empty_msg).color(pal.text_muted).size(12.5));
                    });
                    return;
                }

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in &items {
                            let is_sel = self.selected_id.as_deref() == Some(entry.id.as_str());
                            let frame = egui::Frame::new()
                                .fill(if is_sel { pal.card_selected } else { pal.card })
                                .corner_radius(CornerRadius::same(11))
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if is_sel { pal.border_accent } else { pal.border },
                                ))
                                .inner_margin(Margin::symmetric(11, 9));

                            let resp = frame
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (bg, fg) = Self::badge_color(entry.category, pal);
                                        let tag = self.category_label(entry.category);
                                        egui::Frame::new()
                                            .fill(bg)
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(6, 1))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new(tag).size(9.5).strong().color(fg));
                                            });
                                        if entry.pinned {
                                            egui::Frame::new()
                                                .fill(pal.warn_soft)
                                                .corner_radius(CornerRadius::same(6))
                                                .inner_margin(Margin::symmetric(5, 1))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(self.tr("PIN", "SABİT"))
                                                            .size(9.5)
                                                            .strong()
                                                            .color(pal.warn),
                                                    );
                                                });
                                        }
                                        if entry
                                            .image
                                            .as_ref()
                                            .and_then(|i| i.ocr_text.as_ref())
                                            .is_some()
                                        {
                                            egui::Frame::new()
                                                .fill(pal.accent_soft)
                                                .corner_radius(CornerRadius::same(6))
                                                .inner_margin(Margin::symmetric(5, 1))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new("OCR")
                                                            .size(9.0)
                                                            .strong()
                                                            .color(pal.accent_text),
                                                    );
                                                });
                                        }
                                        if entry.copy_count > 1 {
                                            ui.label(
                                                RichText::new(format!("×{}", entry.copy_count))
                                                    .size(10.0)
                                                    .color(pal.text_subtle),
                                            );
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(model::format_relative_age(
                                                        entry.updated_at,
                                                        now,
                                                    ))
                                                    .size(10.5)
                                                    .color(pal.text_subtle),
                                                );
                                            },
                                        );
                                    });
                                    ui.add_space(5.0);

                                    if let Some(ref img) = entry.image {
                                        ui.horizontal(|ui| {
                                            if let Some(tex) = thumbs.get(&img.file_name) {
                                                let aspect = (img.width as f32 / img.height.max(1) as f32).clamp(0.6, 2.4);
                                                let h = 38.0;
                                                let w = (h * aspect).min(96.0);
                                                ui.image((tex.id(), egui::vec2(w, h)));
                                            }
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(format!("{}×{}", img.width, img.height))
                                                        .size(12.5)
                                                        .strong()
                                                        .color(pal.text),
                                                );
                                                if let Some(ref ocr) = img.ocr_text {
                                                    let snippet = model::single_line_preview(ocr, 36);
                                                    ui.label(
                                                        RichText::new(snippet)
                                                            .size(10.5)
                                                            .color(pal.text_muted),
                                                    );
                                                } else {
                                                    ui.label(
                                                        RichText::new(model::format_bytes(img.byte_size))
                                                            .size(11.0)
                                                            .color(pal.text_muted),
                                                    );
                                                }
                                            });
                                        });
                                    } else {
                                        let preview_src = if !entry.secret_kinds.is_empty()
                                            && self.store.settings.auto_mask_preview
                                            && self.reveal_secret_id.as_deref() != Some(entry.id.as_str())
                                        {
                                            secrets::mask_text(&entry.content).masked
                                        } else {
                                            entry.content.clone()
                                        };
                                        let preview = model::single_line_preview(&preview_src, 86);
                                        ui.label(RichText::new(preview).size(12.5).color(pal.text));
                                    }
                                })
                                .response
                                .interact(egui::Sense::click());

                            if is_sel && scroll_flag {
                                resp.scroll_to_me(Some(egui::Align::Center));
                            }
                            if resp.clicked() {
                                clicked_id = Some(entry.id.clone());
                            }
                            if resp.double_clicked() {
                                quick_paste_entry = Some(entry.clone());
                            }
                            ui.add_space(6.0);
                        }
                    });
            });

        if let Some(id) = clicked_id {
            if self.selected_id.as_deref() != Some(id.as_str()) {
                self.editing_id = None;
            }
            self.selected_id = Some(id);
            self.show_settings = false;
        }
        if let Some(entry) = quick_paste_entry {
            self.paste_entry(ctx, &entry, false);
        }
    }

    fn render_settings(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.label(
            RichText::new(self.tr("Settings", "Ayarlar"))
                .size(18.0)
                .strong(),
        );
        ui.add_space(10.0);
        let mut dirty = false;
        let mut toast_msg: Option<String> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(pal.card)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::same(16))
                    .show(ui, |ui| {
                        let lbl_mask = self.tr(
                            "Auto-mask secrets/PII in previews ([API_KEY_1], [TCKN_1])",
                            "Önizlemede gizli verileri otomatik maskele ([API_KEY_1], [TCKN_1])",
                        );
                        let lbl_skip = self.tr(
                            "Never save clips containing secrets/PII",
                            "Gizli anahtar/IBAN/TCKN içeren kopyaları hiç kaydetme",
                        );
                        let lbl_img = self.tr(
                            "Capture copied images & screenshots (Win+Shift+S)",
                            "Kopyalanan görsel ve ekran görüntülerini yakala (Win+Shift+S)",
                        );

                        dirty |= ui.checkbox(&mut self.store.settings.auto_mask_preview, lbl_mask).changed();
                        ui.add_space(4.0);
                        dirty |= ui.checkbox(&mut self.store.settings.skip_secrets, lbl_skip).changed();
                        ui.add_space(4.0);
                        dirty |= ui.checkbox(&mut self.store.settings.capture_images, lbl_img).changed();

                        if cfg!(target_os = "windows") {
                            let lbl_privacy = self.tr(
                                "Honor Windows clipboard privacy flags (Win+V opt-out)",
                                "Windows pano gizlilik bayraklarına uy (Win+V dışı bırakma)",
                            );
                            let lbl_paste = self.tr(
                                "Auto-paste into previous window on Enter (Ctrl+V)",
                                "Enter ile önceki pencereye otomatik yapıştır (Ctrl+V)",
                            );
                            let lbl_ocr = self.tr(
                                "Auto-extract searchable text (OCR) from screenshots",
                                "Ekran görüntülerinden otomatik metin oku (yerel OCR)",
                            );
                            let lbl_tray = self.tr(
                                "Close button hides to system tray (keep running in background)",
                                "Kapatınca sistem tepsisine küçült (arka planda çalışsın)",
                            );
                            let lbl_auto = self.tr(
                                "Launch ClipDeck automatically when Windows starts",
                                "Windows açıldığında ClipDeck'i otomatik başlat",
                            );

                            ui.add_space(4.0);
                            dirty |= ui.checkbox(&mut self.store.settings.honor_clipboard_privacy, lbl_privacy).changed();
                            ui.add_space(4.0);
                            dirty |= ui.checkbox(&mut self.store.settings.auto_paste_on_enter, lbl_paste).changed();
                            ui.add_space(4.0);
                            dirty |= ui.checkbox(&mut self.store.settings.auto_ocr_images, lbl_ocr).changed();
                            ui.add_space(4.0);
                            dirty |= ui.checkbox(&mut self.store.settings.close_to_tray, lbl_tray).changed();
                            ui.add_space(4.0);
                            let prev_auto = self.store.settings.autostart;
                            if ui.checkbox(&mut self.store.settings.autostart, lbl_auto).changed() {
                                match SystemHooks::set_autostart(self.store.settings.autostart) {
                                    Ok(()) => {
                                        dirty = true;
                                        toast_msg = Some(
                                            self.tr("Auto-start updated.", "Otomatik başlatma güncellendi.")
                                                .to_string(),
                                        );
                                    }
                                    Err(e) => {
                                        self.store.settings.autostart = prev_auto;
                                        toast_msg = Some(format!("Auto-start error: {e}"));
                                    }
                                }
                            }
                        }

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            let lbl_max = self.tr("Max unpinned items:", "Maks. sabitlenmemiş kayıt:");
                            ui.label(lbl_max);
                            let mut max_i32 = self.store.settings.max_items as i32;
                            if ui.add(egui::Slider::new(&mut max_i32, 25..=2000)).changed() {
                                self.store.settings.max_items = max_i32 as usize;
                                self.store.sort_and_prune();
                                dirty = true;
                            }
                        });

                        ui.add_space(14.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(self.tr("Export Backup JSON", "JSON Yedek İndir")).clicked() {
                                match self
                                    .store
                                    .export_json()
                                    .and_then(|j| platform::save_backup_to_downloads(&j))
                                {
                                    Ok(path) => {
                                        toast_msg = Some(format!("Saved: {}", path.file_name().and_then(|n| n.to_str()).unwrap_or("backup.json")));
                                    }
                                    Err(e) => toast_msg = Some(format!("Export error: {e}")),
                                }
                            }

                            if ui.button(self.tr("Import Latest Backup", "Son Yedeği İçe Aktar")).clicked() {
                                match platform::find_latest_backup_in_downloads() {
                                    Some(path) => match fs::read_to_string(&path).and_then(|s| self.store.import_json(&s).map_err(std::io::Error::other)) {
                                        Ok(n) => {
                                            dirty = true;
                                            toast_msg = Some(format!("Imported {n} new clips."));
                                        }
                                        Err(e) => toast_msg = Some(format!("Import error: {e}")),
                                    },
                                    None => {
                                        toast_msg = Some(
                                            self.tr(
                                                "No clipdeck-backup-*.json found in Downloads.",
                                                "İndirilenler'de clipdeck-backup-*.json bulunamadı.",
                                            )
                                            .to_string(),
                                        );
                                    }
                                }
                            }

                            let clr_lbl = self.tr("Clear Unpinned", "Sabitsizleri Sil");
                            if ui.button(RichText::new(clr_lbl).color(pal.danger)).clicked() {
                                for fname in self.store.clear_unpinned() {
                                    self.texture_cache.remove(&fname);
                                }
                                self.selected_id = self.store.entries.first().map(|e| e.id.clone());
                                dirty = true;
                                toast_msg = Some(
                                    self.tr("Unpinned clips cleared.", "Sabitlenmemiş kayıtlar silindi.")
                                        .to_string(),
                                );
                            }
                        });
                    });

                ui.add_space(12.0);
                // Blocked Apps (Password Managers) card
                egui::Frame::new()
                    .fill(pal.card)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::same(16))
                    .show(ui, |ui| {
                        let bl_title = self.tr(
                            "Blocked Apps (never recorded)",
                            "Engellenen Uygulamalar (hiç kaydedilmez)",
                        );
                        ui.label(RichText::new(bl_title).size(13.5).strong());
                        let bl_hint = self.tr(
                            "Copies originating from these executables are ignored locally.",
                            "Bu uygulamalardan kopyalanan metin ve şifreler yerelde atlanır.",
                        );
                        ui.label(RichText::new(bl_hint).size(11.0).color(pal.text_muted));
                        ui.add_space(8.0);

                        let mut remove_idx: Option<usize> = None;
                        ui.horizontal_wrapped(|ui| {
                            for (idx, app_name) in self.store.settings.blacklist_apps.iter().enumerate() {
                                let chip_lbl = format!("{app_name}  ×");
                                let chip = egui::Button::new(RichText::new(chip_lbl).size(11.0).color(pal.text_muted))
                                    .fill(pal.panel)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(12));
                                if ui.add(chip).clicked() {
                                    remove_idx = Some(idx);
                                }
                            }
                        });
                        if let Some(idx) = remove_idx {
                            self.store.settings.blacklist_apps.remove(idx);
                            dirty = true;
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let hint = self.tr("e.g. secretapp.exe", "örn. keepass.exe");
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.blacklist_input)
                                    .hint_text(hint)
                                    .desired_width(210.0),
                            );
                            let add_lbl = self.tr("Add", "Ekle");
                            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if ui.button(add_lbl).clicked() || enter {
                                let clean = self.blacklist_input.trim().to_lowercase();
                                if !clean.is_empty()
                                    && !model::is_blacklisted_process(&clean, &self.store.settings.blacklist_apps)
                                {
                                    let entry_name = if clean.ends_with(".exe") {
                                        clean
                                    } else {
                                        format!("{clean}.exe")
                                    };
                                    self.store.settings.blacklist_apps.push(entry_name);
                                    dirty = true;
                                }
                                self.blacklist_input.clear();
                            }
                            let rst_lbl = self.tr("Reset defaults", "Varsayılan");
                            if ui.button(rst_lbl).clicked() {
                                self.store.settings.blacklist_apps = model::default_blacklist_apps();
                                dirty = true;
                            }
                        });
                    });

                ui.add_space(12.0);
                if cfg!(target_os = "windows") {
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            self.tr("Global hotkey", "Global kısayol"),
                            self.hooks.hotkey_label
                        ))
                        .size(11.5)
                        .color(pal.text_muted),
                    );
                }
                if let Some(path) = ClipStore::data_path() {
                    ui.label(
                        RichText::new(format!("{}: {}", self.tr("Storage", "Kayıt yeri"), path.display()))
                            .size(11.0)
                            .color(pal.text_subtle),
                    );
                }
                ui.label(
                    RichText::new(self.tr(
                        "100% offline · zero telemetry · no network requests.",
                        "%100 çevrimdışı · telemetri yok · ağ isteği yok.",
                    ))
                    .size(11.0)
                    .color(pal.accent_text),
                );
            });

        if dirty {
            self.persist();
        }
        if let Some(m) = toast_msg {
            self.toast(m);
        }
    }

    fn render_detail_panel(&mut self, ctx: &egui::Context, pal: &Palette) {
        let mut action_copy_text: Option<(String, String)> = None;
        let mut action_copy_img: Option<String> = None;
        let mut action_paste: Option<(ClipEntry, bool)> = None;
        let mut action_save_png: Option<(String, String)> = None;
        let mut action_ocr: Option<(String, String)> = None;
        let mut action_pin: Option<String> = None;
        let mut action_delete: Option<String> = None;
        let mut action_toggle_reveal: Option<String> = None;
        let mut action_save_edit: Option<(String, String)> = None;

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                if self.show_settings {
                    self.render_settings(ui, pal);
                    return;
                }

                let selected = self
                    .selected_id
                    .as_deref()
                    .and_then(|id| self.store.entries.iter().find(|e| e.id == id))
                    .cloned();

                let Some(entry) = selected else {
                    ui.add_space(90.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(self.tr(
                                "Select a clip on the left to inspect, mask, edit or transform.",
                                "İncelemek, maskelemek, düzenlemek veya dönüştürmek için soldan bir kayıt seç.",
                            ))
                            .color(pal.text_muted),
                        );
                    });
                    return;
                };

                // IMAGE DETAIL VIEW
                if let Some(ref img) = entry.image {
                    let ocr_busy = self.ocr_pending.contains(&entry.id);
                    ui.horizontal_wrapped(|ui| {
                        let paste_lbl = if self.store.settings.auto_paste_on_enter && self.fg_tracker.has_target() {
                            self.tr("Paste Image", "Yapıştır")
                        } else {
                            self.tr("Copy Image", "Görseli Kopyala")
                        };
                        let copy_btn = egui::Button::new(
                            RichText::new(paste_lbl)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(pal.accent)
                        .corner_radius(CornerRadius::same(8));
                        if ui.add(copy_btn).clicked() {
                            if self.store.settings.auto_paste_on_enter && self.fg_tracker.has_target() {
                                action_paste = Some((entry.clone(), false));
                            } else {
                                action_copy_img = Some(img.file_name.clone());
                            }
                        }
                        if self.store.settings.auto_paste_on_enter
                            && self.fg_tracker.has_target()
                            && ui.button(self.tr("Copy Only", "Kopyala")).clicked()
                        {
                            action_copy_img = Some(img.file_name.clone());
                        }
                        let ocr_lbl = if ocr_busy {
                            self.tr("Reading OCR…", "Okunuyor…")
                        } else if img.ocr_text.is_some() {
                            self.tr("Re-run OCR", "OCR Yenile")
                        } else {
                            self.tr("Extract Text (OCR)", "Metni Oku (OCR)")
                        };
                        if ui.add_enabled(!ocr_busy, egui::Button::new(ocr_lbl)).clicked() {
                            action_ocr = Some((entry.id.clone(), img.file_name.clone()));
                        }
                        if ui.button(self.tr("Save PNG", "PNG Kaydet")).clicked() {
                            action_save_png = Some((img.file_name.clone(), format!("clipdeck-{}.png", &entry.hash[..8])));
                        }
                        let pin_lbl = if entry.pinned {
                            self.tr("Unpin", "Çöz")
                        } else {
                            self.tr("Pin", "Sabitle")
                        };
                        if ui.button(pin_lbl).clicked() {
                            action_pin = Some(entry.id.clone());
                        }
                        if ui.button(RichText::new(self.tr("Delete", "Sil")).color(pal.danger)).clicked() {
                            action_delete = Some(entry.id.clone());
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{}×{} · {} · ×{}",
                            img.width,
                            img.height,
                            model::format_bytes(img.byte_size),
                            entry.copy_count
                        ))
                        .size(11.5)
                        .color(pal.text_muted),
                    );
                    ui.add_space(10.0);

                    if let Some(ref ocr) = img.ocr_text {
                        egui::Frame::new()
                            .fill(pal.panel)
                            .corner_radius(CornerRadius::same(10))
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(self.tr("Extracted Text (OCR)", "Okunan Metin (OCR)"))
                                            .size(11.5)
                                            .strong()
                                            .color(pal.accent_text),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button(self.tr("Copy OCR", "OCR Kopyala")).clicked() {
                                            action_copy_text = Some((
                                                ocr.clone(),
                                                self.tr("OCR text copied.", "OCR metni kopyalandı.").to_string(),
                                            ));
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("ocr_scroll")
                                    .max_height(110.0)
                                    .show(ui, |ui| {
                                        ui.add(egui::Label::new(RichText::new(ocr).monospace().size(11.5)).selectable(true).wrap());
                                    });
                            });
                        ui.add_space(10.0);
                    }

                    if let Some(tex) = self.load_texture(ctx, &img.file_name) {
                        egui::Frame::new()
                            .fill(pal.code_bg)
                            .corner_radius(CornerRadius::same(12))
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                let avail = ui.available_size();
                                let aspect = img.width as f32 / img.height.max(1) as f32;
                                let mut w = avail.x;
                                let mut h = w / aspect;
                                let max_h = avail.y.max(160.0);
                                if h > max_h {
                                    h = max_h;
                                    w = h * aspect;
                                }
                                ui.centered_and_justified(|ui| {
                                    ui.image((tex.id(), egui::vec2(w, h)));
                                });
                            });
                    }
                    return;
                }

                // TEXT / CODE / SECRET DETAIL VIEW
                let has_secrets = !entry.secret_kinds.is_empty();
                let is_revealed = self.reveal_secret_id.as_deref() == Some(entry.id.as_str());
                let is_editing = self.editing_id.as_deref() == Some(entry.id.as_str());
                let masked_result = if has_secrets {
                    Some(secrets::mask_text(&entry.content))
                } else {
                    None
                };

                if has_secrets {
                    let tags = entry
                        .secret_kinds
                        .iter()
                        .map(|k| k.label())
                        .collect::<Vec<_>>()
                        .join(", ");
                    egui::Frame::new()
                        .fill(pal.danger_soft)
                        .corner_radius(CornerRadius::same(10))
                        .stroke(Stroke::new(1.0_f32, pal.danger))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{}: {tags}",
                                        self.tr("Sensitive data detected", "Hassas veri algılandı")
                                    ))
                                    .strong()
                                    .size(12.0)
                                    .color(pal.danger),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let rev_lbl = if is_revealed {
                                        self.tr("Mask", "Gizle")
                                    } else {
                                        self.tr("Reveal", "Göster")
                                    };
                                    if ui.button(rev_lbl).clicked() {
                                        action_toggle_reveal = Some(entry.id.clone());
                                    }
                                });
                            });
                        });
                    ui.add_space(10.0);
                }

                // Primary toolbar
                ui.horizontal_wrapped(|ui| {
                    let can_autopaste = self.store.settings.auto_paste_on_enter
                        && win_integration::is_windows_supported()
                        && self.fg_tracker.has_target();
                    let primary_lbl = if can_autopaste {
                        self.tr("Paste", "Yapıştır")
                    } else {
                        self.tr("Copy", "Kopyala")
                    };
                    let copy_btn = egui::Button::new(
                        RichText::new(primary_lbl)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(pal.accent)
                    .corner_radius(CornerRadius::same(8));
                    if ui.add(copy_btn).clicked() {
                        if can_autopaste {
                            action_paste = Some((entry.clone(), false));
                        } else {
                            action_copy_text = Some((
                                entry.content.clone(),
                                self.tr("Original copied.", "Orijinal kopyalandı.").to_string(),
                            ));
                        }
                    }

                    if can_autopaste && ui.button(self.tr("Copy Raw", "Ham Kopyala")).clicked() {
                        action_copy_text = Some((
                            entry.content.clone(),
                            self.tr("Original copied.", "Orijinal kopyalandı.")
                                .to_string(),
                        ));
                    }

                    if let Some(ref mask) = masked_result {
                        if ui
                            .button(format!(
                                "{} ({})",
                                self.tr("Copy Masked", "Maskeli"),
                                mask.count
                            ))
                            .clicked()
                        {
                            action_copy_text = Some((
                                mask.masked.clone(),
                                self.tr("Safe masked text copied!", "Güvenli maskeli metin kopyalandı!").to_string(),
                            ));
                        }
                    }

                    let edit_lbl = if is_editing {
                        self.tr("Save Edit", "Kaydet")
                    } else {
                        self.tr("Edit", "Düzenle")
                    };
                    if ui.button(edit_lbl).clicked() {
                        if is_editing {
                            action_save_edit = Some((entry.id.clone(), self.edit_buffer.clone()));
                        } else {
                            self.editing_id = Some(entry.id.clone());
                            self.edit_buffer = entry.content.clone();
                        }
                    }

                    let tr_btn_lbl = if self.show_transforms {
                        self.tr("Transforms ▾", "Dönüştür ▾")
                    } else {
                        self.tr("Transforms ▸", "Dönüştür ▸")
                    };
                    if ui.button(tr_btn_lbl).clicked() {
                        self.show_transforms = !self.show_transforms;
                    }

                    let pin_lbl = if entry.pinned {
                        self.tr("Unpin", "Çöz")
                    } else {
                        self.tr("Pin", "Sabitle")
                    };
                    if ui.button(pin_lbl).clicked() {
                        action_pin = Some(entry.id.clone());
                    }

                    if ui.button(RichText::new(self.tr("Delete", "Sil")).color(pal.danger)).clicked() {
                        action_delete = Some(entry.id.clone());
                    }
                });

                // Smart transform drawer
                if self.show_transforms {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(pal.panel)
                        .corner_radius(CornerRadius::same(10))
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let lang = self.store.settings.language;
                                if let Some(pretty) = transforms::pretty_json(&entry.content) {
                                    if ui.button("Pretty JSON").clicked() {
                                        action_copy_text = Some((pretty, "Pretty JSON copied.".to_string()));
                                    }
                                }
                                if let Some(mini) = transforms::minify_json(&entry.content) {
                                    if ui.button("Minify JSON").clicked() {
                                        action_copy_text = Some((mini, "Minified JSON copied.".to_string()));
                                    }
                                }
                                if ui.button("Base64 Enc").clicked() {
                                    action_copy_text = Some((transforms::base64_encode(&entry.content), "Base64 encoded.".to_string()));
                                }
                                if let Some(dec) = transforms::base64_decode(&entry.content) {
                                    if ui.button("Base64 Dec").clicked() {
                                        action_copy_text = Some((dec, "Base64 decoded.".to_string()));
                                    }
                                }
                                if ui.button("URL Enc").clicked() {
                                    action_copy_text = Some((transforms::url_encode(&entry.content), "URL encoded.".to_string()));
                                }
                                if let Some(udec) = transforms::url_decode(&entry.content) {
                                    if udec != entry.content && ui.button("URL Dec").clicked() {
                                        action_copy_text = Some((udec, "URL decoded.".to_string()));
                                    }
                                }
                                if ui.button(self.tr("Plain", "Düz")).clicked() {
                                    action_copy_text = Some((transforms::normalize_plain_text(&entry.content), "Plain text copied.".to_string()));
                                }
                                if ui.button("Strip MD").clicked() {
                                    action_copy_text = Some((transforms::strip_markdown(&entry.content), "Markdown stripped.".to_string()));
                                }
                                if ui.button("UPPER").clicked() {
                                    action_copy_text = Some((transforms::to_upper(&entry.content, lang), "Uppercase copied.".to_string()));
                                }
                                if ui.button("lower").clicked() {
                                    action_copy_text = Some((transforms::to_lower(&entry.content, lang), "Lowercase copied.".to_string()));
                                }
                                if ui.button(self.tr("Sort", "Sırala")).clicked() {
                                    action_copy_text = Some((transforms::sort_lines(&entry.content), "Sorted lines copied.".to_string()));
                                }
                                if ui.button(self.tr("Dedupe", "Tekilleştir")).clicked() {
                                    action_copy_text = Some((transforms::dedupe_lines(&entry.content), "Unique lines copied.".to_string()));
                                }
                            });
                        });
                }

                ui.add_space(9.0);
                let chars = entry.content.chars().count();
                let lines = entry.content.lines().count();
                ui.label(
                    RichText::new(format!(
                        "{} · {chars} chars · {lines} lines · ×{}",
                        self.category_label(entry.category),
                        entry.copy_count
                    ))
                    .size(11.0)
                    .color(pal.text_subtle),
                );
                ui.add_space(7.0);

                egui::Frame::new()
                    .fill(pal.code_bg)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::same(13))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if is_editing {
                                    ui.add(
                                        egui::TextEdit::multiline(&mut self.edit_buffer)
                                            .font(egui::TextStyle::Monospace)
                                            .frame(false)
                                            .desired_width(f32::INFINITY),
                                    );
                                } else {
                                    let masked_view = has_secrets
                                        && self.store.settings.auto_mask_preview
                                        && !is_revealed;
                                    let text_to_show = if masked_view {
                                        masked_result
                                            .map(|m| m.masked)
                                            .unwrap_or_else(|| entry.content.clone())
                                    } else {
                                        entry.content.clone()
                                    };
                                    syntax::render_highlighted_text(
                                        ui,
                                        &text_to_show,
                                        entry.category,
                                        pal,
                                        pal.dark,
                                        masked_view,
                                    );
                                }
                            });
                    });
            });

        if let Some((txt, msg)) = action_copy_text {
            self.write_clipboard_text(&txt, &msg);
        }
        if let Some(fname) = action_copy_img {
            self.write_clipboard_image(&fname);
        }
        if let Some((entry, raw_mode)) = action_paste {
            self.paste_entry(ctx, &entry, raw_mode);
        }
        if let Some((entry_id, fname)) = action_ocr {
            self.trigger_ocr(entry_id, fname, true);
        }
        if let Some((fname, suggested)) = action_save_png {
            if let Some(src) = ClipStore::image_full_path(&fname) {
                match platform::save_png_to_downloads(&src, &suggested) {
                    Ok(dest) => self.toast(format!(
                        "Saved: {}",
                        dest.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(&suggested)
                    )),
                    Err(e) => self.toast(format!("Save error: {e}")),
                }
            }
        }
        if let Some((id, new_text)) = action_save_edit {
            if self.store.update_entry_content(&id, new_text, Utc::now()) {
                self.editing_id = None;
                self.persist();
                let msg = self.tr("Clip updated.", "Kayıt güncellendi.");
                self.toast(msg);
            }
        }
        if let Some(id) = action_pin {
            self.store.toggle_pin(&id);
            self.persist();
        }
        if let Some(id) = action_delete {
            if let Some(removed_img) = self.store.delete_entry(&id) {
                self.texture_cache.remove(&removed_img);
            }
            if self.selected_id.as_deref() == Some(id.as_str()) {
                self.selected_id = self.store.entries.first().map(|e| e.id.clone());
            }
            self.editing_id = None;
            self.persist();
            let msg = self.tr("Clip deleted.", "Kayıt silindi.");
            self.toast(msg);
        }
        if let Some(id) = action_toggle_reveal {
            if self.reveal_secret_id.as_deref() == Some(id.as_str()) {
                self.reveal_secret_id = None;
            } else {
                self.reveal_secret_id = Some(id);
            }
        }
    }

    fn render_footer(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::TopBottomPanel::bottom("footer")
            .frame(
                egui::Frame::new()
                    .fill(pal.panel)
                    .inner_margin(Margin::symmetric(16, 7))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let total = self.store.entries.len();
                    let secrets_n = self
                        .store
                        .entries
                        .iter()
                        .filter(|e| !e.secret_kinds.is_empty())
                        .count();
                    let imgs_n = self.store.entries.iter().filter(|e| e.image.is_some()).count();
                    let mut stats = format!(
                        "{total} {} · {imgs_n} {} · {secrets_n} {}",
                        self.tr("clips", "kayıt"),
                        self.tr("imgs", "görsel"),
                        self.tr("protected", "korumalı"),
                    );
                    if self.skipped_private_count > 0 {
                        stats.push_str(&format!(
                            " · {} {}",
                            self.skipped_private_count,
                            self.tr("blocked", "engellendi")
                        ));
                    }
                    stats.push_str(&format!(" · 100% {}", self.tr("local", "yerel")));
                    ui.label(RichText::new(stats).size(11.0).color(pal.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some((ref msg, ts)) = self.status_toast {
                            if ts.elapsed() < Duration::from_secs(3) {
                                ui.label(RichText::new(msg).size(11.5).strong().color(pal.accent_text));
                                return;
                            }
                        }
                        ui.label(
                            RichText::new(self.tr(
                                "↑↓ select · Enter paste · Shift+Enter raw · Ctrl+P pin · Del remove",
                                "↑↓ seç · Enter yapıştır · Shift+Enter ham · Ctrl+P sabitle · Del sil",
                            ))
                            .size(10.5)
                            .color(pal.text_subtle),
                        );
                    });
                });
            });
    }
}

impl eframe::App for ClipDeckApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested())
            && self.store.settings.close_to_tray
            && !self.force_quit
            && cfg!(target_os = "windows")
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // Remember the most recent non-ClipDeck window before focusing/pasting
        self.fg_tracker.update();
        self.poll_ocr_results();
        self.poll_system_hooks(ctx);
        self.handle_keyboard_shortcuts(ctx);
        self.poll_clipboard();
        let pal = ui_theme::apply_theme(ctx, self.store.settings.theme);

        self.render_top_bar(ctx, &pal);
        self.render_footer(ctx, &pal);
        self.render_list_panel(ctx, &pal);
        self.render_detail_panel(ctx, &pal);

        ctx.request_repaint_after(Duration::from_millis(250));
    }
}
