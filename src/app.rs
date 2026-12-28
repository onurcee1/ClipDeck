use std::time::{Duration, Instant};

use arboard::Clipboard;
use chrono::Utc;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::model::{self, ClipCategory, ClipEntry, Language, ThemeMode};
use crate::secrets;
use crate::store::ClipStore;
use crate::ui_theme::{self, Palette};

pub struct ClipDeckApp {
    store: ClipStore,
    clipboard: Option<Clipboard>,
    last_seen_hash: Option<String>,
    last_poll: Instant,
    paused: bool,
    search: String,
    active_category: ClipCategory,
    selected_id: Option<String>,
    reveal_secret_id: Option<String>,
    show_settings: bool,
    status_toast: Option<(String, Instant)>,
    focus_search: bool,
}

impl ClipDeckApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let store = ClipStore::load();
        ui_theme::apply_theme(&cc.egui_ctx, store.settings.theme);

        let mut clipboard = Clipboard::new().ok();
        let last_seen_hash = clipboard
            .as_mut()
            .and_then(|cb| cb.get_text().ok())
            .filter(|t| !t.trim().is_empty())
            .map(|t| model::content_hash(&t));

        let selected_id = store.entries.first().map(|e| e.id.clone());

        Self {
            store,
            clipboard,
            last_seen_hash,
            last_poll: Instant::now() - Duration::from_secs(1),
            paused: false,
            search: String::new(),
            active_category: ClipCategory::All,
            selected_id,
            reveal_secret_id: None,
            show_settings: false,
            status_toast: None,
            focus_search: false,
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

    fn poll_clipboard(&mut self) {
        if self.paused {
            return;
        }
        if self.last_poll.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.last_poll = Instant::now();

        if self.clipboard.is_none() {
            self.clipboard = Clipboard::new().ok();
        }
        let Some(cb) = self.clipboard.as_mut() else {
            return;
        };
        let Ok(text) = cb.get_text() else {
            return;
        };
        if text.trim().is_empty() {
            return;
        }
        let hash = model::content_hash(&text);
        if self.last_seen_hash.as_deref() == Some(hash.as_str()) {
            return;
        }
        self.last_seen_hash = Some(hash);

        if self.store.push_clip(text, Utc::now()) {
            if self.selected_id.is_none() {
                self.selected_id = self.store.entries.first().map(|e| e.id.clone());
            }
            self.persist();
        }
    }

    fn write_clipboard(&mut self, text: &str, ok_msg: &str) {
        if self.clipboard.is_none() {
            self.clipboard = Clipboard::new().ok();
        }
        if let Some(cb) = self.clipboard.as_mut() {
            if cb.set_text(text.to_string()).is_ok() {
                // Prevent feedback loop from re-capturing our own transformed write
                self.last_seen_hash = Some(model::content_hash(text));
                self.toast(ok_msg);
                return;
            }
        }
        self.toast(self.tr("Clipboard unavailable", "Panoya erişilemedi"));
    }

    fn category_label(&self, cat: ClipCategory) -> &'static str {
        match cat {
            ClipCategory::All => self.tr("All", "Tümü"),
            ClipCategory::Pinned => self.tr("Pinned", "Sabit"),
            ClipCategory::Code => self.tr("Code", "Kod"),
            ClipCategory::Link => self.tr("Links", "Link"),
            ClipCategory::Secret => self.tr("Secrets", "Gizli"),
            ClipCategory::Text => self.tr("Text", "Metin"),
        }
    }

    fn badge_color(cat: ClipCategory, pal: &Palette) -> (Color32, Color32) {
        match cat {
            ClipCategory::Secret => (pal.danger_soft, pal.danger),
            ClipCategory::Code => (pal.accent_soft, pal.accent_text),
            ClipCategory::Link => (Color32::from_rgba_unmultiplied(59, 130, 246, 30), pal.link_color),
            ClipCategory::Pinned => (pal.warn_soft, pal.warn),
            _ => (
                Color32::from_rgba_unmultiplied(148, 163, 184, 28),
                pal.text_muted,
            ),
        }
    }

    fn render_top_bar(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.panel)
                    .inner_margin(Margin::symmetric(14, 10))
                    .stroke(Stroke::new(1.0, pal.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("ClipDeck")
                            .size(16.5)
                            .strong()
                            .color(pal.text),
                    );
                    let status_text = if self.paused {
                        self.tr("PAUSED", "DURAKLATILDI")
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
                            ui.label(RichText::new(status_text).size(10.0).strong().color(sfg));
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let gear_label = if self.show_settings {
                            self.tr("Done", "Kapat")
                        } else {
                            self.tr("Settings", "Ayarlar")
                        };
                        if ui.button(gear_label).clicked() {
                            self.show_settings = !self.show_settings;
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

                ui.add_space(8.0);
                let search_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(self.tr(
                            "Search clipboard history… (Ctrl+F)",
                            "Pano geçmişinde ara… (Ctrl+F)",
                        ))
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(10, 6)),
                );
                if self.focus_search {
                    search_resp.request_focus();
                    self.focus_search = false;
                }

                ui.add_space(7.0);
                ui.horizontal_wrapped(|ui| {
                    let cats = [
                        ClipCategory::All,
                        ClipCategory::Pinned,
                        ClipCategory::Code,
                        ClipCategory::Link,
                        ClipCategory::Secret,
                        ClipCategory::Text,
                    ];
                    for cat in cats {
                        let selected = self.active_category == cat;
                        let count = self.store.filtered(cat, "").len();
                        let label = format!("{} ({count})", self.category_label(cat));
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .size(11.5)
                                .color(if selected { pal.accent_text } else { pal.text_muted }),
                        )
                        .fill(if selected { pal.accent_soft } else { pal.card })
                        .stroke(Stroke::new(
                            1.0,
                            if selected { pal.border_accent } else { pal.border },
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
        let mut quick_copy: Option<(String, String)> = None;

        egui::SidePanel::left("clip_list")
            .resizable(true)
            .default_width(340.0)
            .min_width(250.0)
            .max_width(520.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg)
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0, pal.border)),
            )
            .show(ctx, |ui| {
                if items.is_empty() {
                    ui.add_space(48.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(self.tr(
                                "No clips yet. Copy any text to capture it locally.",
                                "Henüz kayıt yok. Herhangi bir metin kopyala, yerelde yakalansın.",
                            ))
                            .color(pal.text_muted)
                            .size(12.5),
                        );
                    });
                    return;
                }

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in &items {
                            let is_sel = self.selected_id.as_deref() == Some(entry.id.as_str());
                            let preview_src = if !entry.secret_kinds.is_empty()
                                && self.store.settings.auto_mask_preview
                                && self.reveal_secret_id.as_deref() != Some(entry.id.as_str())
                            {
                                secrets::mask_text(&entry.content).masked
                            } else {
                                entry.content.clone()
                            };
                            let preview = model::single_line_preview(&preview_src, 78);

                            let frame = egui::Frame::new()
                                .fill(if is_sel { pal.card_selected } else { pal.card })
                                .corner_radius(CornerRadius::same(10))
                                .stroke(Stroke::new(
                                    1.0,
                                    if is_sel { pal.border_accent } else { pal.border },
                                ))
                                .inner_margin(Margin::symmetric(10, 8));

                            let resp = frame
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (bg, fg) = Self::badge_color(entry.category, pal);
                                        let tag = if entry.pinned {
                                            self.tr("PIN", "SABİT")
                                        } else {
                                            self.category_label(entry.category)
                                        };
                                        egui::Frame::new()
                                            .fill(bg)
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(6, 1))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(tag)
                                                        .size(10.0)
                                                        .strong()
                                                        .color(fg),
                                                );
                                            });
                                        if entry.copy_count > 1 {
                                            ui.label(
                                                RichText::new(format!("×{}", entry.copy_count))
                                                    .size(10.5)
                                                    .color(pal.text_muted),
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
                                                    .color(pal.text_muted),
                                                );
                                            },
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(preview).size(12.5).color(pal.text),
                                    );
                                })
                                .response
                                .interact(egui::Sense::click());

                            if resp.clicked() {
                                clicked_id = Some(entry.id.clone());
                            }
                            if resp.double_clicked() {
                                if !entry.secret_kinds.is_empty()
                                    && self.store.settings.auto_mask_preview
                                {
                                    let masked = secrets::mask_text(&entry.content).masked;
                                    quick_copy = Some((
                                        masked,
                                        self.tr("Copied masked version.", "Maskeli kopyalandı.")
                                            .to_string(),
                                    ));
                                } else {
                                    quick_copy = Some((
                                        entry.content.clone(),
                                        self.tr("Copied to clipboard.", "Panoya kopyalandı.")
                                            .to_string(),
                                    ));
                                }
                            }
                            ui.add_space(6.0);
                        }
                    });
            });

        if let Some(id) = clicked_id {
            self.selected_id = Some(id);
            self.show_settings = false;
        }
        if let Some((txt, msg)) = quick_copy {
            self.write_clipboard(&txt, &msg);
        }
    }

    fn render_settings(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.heading(self.tr("Settings", "Ayarlar"));
        ui.add_space(8.0);
        let mut dirty = false;

        egui::Frame::new()
            .fill(pal.card)
            .corner_radius(CornerRadius::same(12))
            .stroke(Stroke::new(1.0, pal.border))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                dirty |= ui
                    .checkbox(
                        &mut self.store.settings.auto_mask_preview,
                        self.tr(
                            "Mask detected secrets/PII in previews by default",
                            "Algılanan gizli anahtarları önizlemede otomatik maskele",
                        ),
                    )
                    .changed();
                ui.add_space(4.0);
                dirty |= ui
                    .checkbox(
                        &mut self.store.settings.skip_secrets,
                        self.tr(
                            "Do not store clips containing API keys, JWTs, IBANs or TCKN",
                            "API key, JWT, IBAN veya TCKN içeren kopyaları hiç kaydetme",
                        ),
                    )
                    .changed();
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(self.tr("Max unpinned items:", "Maks. sabitlenmemiş kayıt:"));
                    let mut max_i32 = self.store.settings.max_items as i32;
                    if ui
                        .add(egui::Slider::new(&mut max_i32, 25..=2000))
                        .changed()
                    {
                        self.store.settings.max_items = max_i32 as usize;
                        self.store.sort_and_prune();
                        dirty = true;
                    }
                });
                ui.add_space(12.0);
                if ui
                    .button(RichText::new(self.tr(
                        "Clear all unpinned clips",
                        "Sabitlenmemiş tüm kayıtları sil",
                    )).color(pal.danger))
                    .clicked()
                {
                    self.store.clear_unpinned();
                    self.selected_id = self.store.entries.first().map(|e| e.id.clone());
                    self.toast(self.tr("Unpinned clips cleared.", "Sabitlenmemiş kayıtlar temizlendi."));
                    dirty = true;
                }
            });

        ui.add_space(12.0);
        if let Some(path) = ClipStore::data_path() {
            ui.label(
                RichText::new(format!(
                    "{}: {}",
                    self.tr("Local file", "Yerel dosya"),
                    path.display()
                ))
                .size(11.0)
                .color(pal.text_muted),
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

        if dirty {
            self.persist();
        }
    }

    fn render_detail_panel(&mut self, ctx: &egui::Context, pal: &Palette) {
        let mut action_copy: Option<(String, String)> = None;
        let mut action_pin: Option<String> = None;
        let mut action_delete: Option<String> = None;
        let mut action_toggle_reveal: Option<String> = None;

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
                    ui.add_space(80.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(self.tr(
                                "Select a clip on the left to inspect, mask or transform.",
                                "İncelemek, maskelemek veya dönüştürmek için soldan bir kayıt seç.",
                            ))
                            .color(pal.text_muted),
                        );
                    });
                    return;
                };

                let has_secrets = !entry.secret_kinds.is_empty();
                let is_revealed = self.reveal_secret_id.as_deref() == Some(entry.id.as_str());
                let masked_result = if has_secrets {
                    Some(secrets::mask_text(&entry.content))
                } else {
                    None
                };

                // Secret warning banner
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
                        .stroke(Stroke::new(1.0, pal.danger))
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
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let rev_lbl = if is_revealed {
                                            self.tr("Mask", "Gizle")
                                        } else {
                                            self.tr("Reveal", "Göster")
                                        };
                                        if ui.button(rev_lbl).clicked() {
                                            action_toggle_reveal = Some(entry.id.clone());
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(10.0);
                }

                // Action toolbar
                ui.horizontal_wrapped(|ui| {
                    let copy_btn = egui::Button::new(
                        RichText::new(self.tr("Copy Original", "Orijinali Kopyala"))
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(pal.accent)
                    .corner_radius(CornerRadius::same(8));
                    if ui.add(copy_btn).clicked() {
                        action_copy = Some((
                            entry.content.clone(),
                            self.tr("Original copied.", "Orijinal kopyalandı.").to_string(),
                        ));
                    }

                    if let Some(ref mask) = masked_result {
                        if ui
                            .button(format!(
                                "{} ({})",
                                self.tr("Copy Masked", "Maskeli Kopyala"),
                                mask.count
                            ))
                            .clicked()
                        {
                            action_copy = Some((
                                mask.masked.clone(),
                                self.tr(
                                    "Safe masked text copied!",
                                    "Güvenli maskeli metin kopyalandı!",
                                )
                                .to_string(),
                            ));
                        }
                    }

                    if ui.button(self.tr("Plain Text", "Düz Metin")).clicked() {
                        action_copy = Some((
                            model::normalize_plain_text(&entry.content),
                            self.tr("Plain text copied.", "Düz metin kopyalandı.").to_string(),
                        ));
                    }

                    if let Some(pretty) = model::try_pretty_json(&entry.content) {
                        if ui.button("Pretty JSON").clicked() {
                            action_copy = Some((
                                pretty,
                                self.tr("Formatted JSON copied.", "Düzenli JSON kopyalandı.")
                                    .to_string(),
                            ));
                        }
                    }

                    let pin_lbl = if entry.pinned {
                        self.tr("Unpin", "Sabiti Kaldır")
                    } else {
                        self.tr("Pin", "Sabitle")
                    };
                    if ui.button(pin_lbl).clicked() {
                        action_pin = Some(entry.id.clone());
                    }

                    if ui
                        .button(RichText::new(self.tr("Delete", "Sil")).color(pal.danger))
                        .clicked()
                    {
                        action_delete = Some(entry.id.clone());
                    }
                });

                ui.add_space(10.0);

                // Metadata strip
                let chars = entry.content.chars().count();
                let lines = entry.content.lines().count();
                ui.label(
                    RichText::new(format!(
                        "{} · {chars} chars · {lines} lines · ×{}",
                        self.category_label(entry.category),
                        entry.copy_count
                    ))
                    .size(11.0)
                    .color(pal.text_muted),
                );
                ui.add_space(8.0);

                // Code / content viewer
                let mut shown_text = if has_secrets
                    && self.store.settings.auto_mask_preview
                    && !is_revealed
                {
                    masked_result
                        .map(|m| m.masked)
                        .unwrap_or_else(|| entry.content.clone())
                } else {
                    entry.content.clone()
                };

                egui::Frame::new()
                    .fill(pal.code_bg)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut shown_text)
                                        .font(egui::TextStyle::Monospace)
                                        .frame(false)
                                        .desired_width(f32::INFINITY)
                                        .interactive(true),
                                );
                            });
                    });
            });

        if let Some((txt, msg)) = action_copy {
            self.write_clipboard(&txt, &msg);
        }
        if let Some(id) = action_pin {
            self.store.toggle_pin(&id);
            self.persist();
        }
        if let Some(id) = action_delete {
            self.store.delete_entry(&id);
            if self.selected_id.as_deref() == Some(id.as_str()) {
                self.selected_id = self.store.entries.first().map(|e| e.id.clone());
            }
            self.persist();
            self.toast(self.tr("Clip deleted.", "Kayıt silindi."));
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
                    .inner_margin(Margin::symmetric(14, 6))
                    .stroke(Stroke::new(1.0, pal.border)),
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
                    ui.label(
                        RichText::new(format!(
                            "{total} {} · {secrets_n} {} · 100% {}",
                            self.tr("items", "kayıt"),
                            self.tr("protected", "korumalı"),
                            self.tr("local", "yerel")
                        ))
                        .size(11.0)
                        .color(pal.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some((ref msg, ts)) = self.status_toast {
                            if ts.elapsed() < Duration::from_secs(3) {
                                ui.label(
                                    RichText::new(msg)
                                        .size(11.5)
                                        .strong()
                                        .color(pal.accent_text),
                                );
                            }
                        } else {
                            ui.label(
                                RichText::new(self.tr(
                                    "Double-click to copy · Ctrl+F search",
                                    "Çift tıkla kopyala · Ctrl+F ara",
                                ))
                                .size(10.5)
                                .color(pal.text_muted),
                            );
                        }
                    });
                });
            });
    }
}

impl eframe::App for ClipDeckApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| (i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::K)) && i.modifiers.command) {
            self.focus_search = true;
        }
        self.poll_clipboard();
        let pal = ui_theme::apply_theme(ctx, self.store.settings.theme);

        self.render_top_bar(ctx, &pal);
        self.render_footer(ctx, &pal);
        self.render_list_panel(ctx, &pal);
        self.render_detail_panel(ctx, &pal);

        // Smooth lightweight polling while staying nearly zero CPU
        ctx.request_repaint_after(Duration::from_millis(450));
    }
}
