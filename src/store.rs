use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use directories::ProjectDirs;
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};
use serde::{Deserialize, Serialize};

use crate::model::{self, AppSettings, ClipCategory, ClipEntry};
use crate::secrets;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ClipStore {
    pub entries: Vec<ClipEntry>,
    pub settings: AppSettings,
}

impl ClipStore {
    pub fn data_dir() -> Option<PathBuf> {
        let dirs = ProjectDirs::from("io", "onurcee1", "ClipDeck")?;
        Some(dirs.data_local_dir().to_path_buf())
    }

    pub fn data_path() -> Option<PathBuf> {
        Some(Self::data_dir()?.join("history.json"))
    }

    pub fn images_dir() -> Option<PathBuf> {
        Some(Self::data_dir()?.join("images"))
    }

    pub fn image_full_path(file_name: &str) -> Option<PathBuf> {
        if file_name.contains("..") || file_name.contains('/') || file_name.contains('\\') {
            return None;
        }
        Some(Self::images_dir()?.join(file_name))
    }

    pub fn load() -> Self {
        let Some(path) = Self::data_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(path) = Self::data_path() else {
            return Err("Could not determine OS data directory".to_string());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    pub fn push_clip(&mut self, content: String, now: DateTime<Utc>) -> bool {
        if content.trim().is_empty() {
            return false;
        }
        let candidate = model::make_entry(content, now);
        if self.settings.skip_secrets && candidate.category == ClipCategory::Secret {
            return false;
        }

        if let Some(pos) = self
            .entries
            .iter()
            .position(|e| e.image.is_none() && e.hash == candidate.hash)
        {
            let mut existing = self.entries.remove(pos);
            existing.updated_at = now;
            existing.copy_count = existing.copy_count.saturating_add(1);
            self.entries.insert(0, existing);
        } else {
            self.entries.insert(0, candidate);
        }

        self.sort_and_prune();
        true
    }

    /// Saves an image clip and returns `Ok(Some((entry_id, file_name, is_new)))` if stored.
    pub fn push_image_clip(
        &mut self,
        rgba_bytes: &[u8],
        width: usize,
        height: usize,
        now: DateTime<Utc>,
    ) -> Result<Option<(String, String, bool)>, String> {
        if !self.settings.capture_images || width == 0 || height == 0 {
            return Ok(None);
        }
        let hash = model::bytes_hash(rgba_bytes);
        if let Some(pos) = self
            .entries
            .iter()
            .position(|e| e.image.is_some() && e.hash == hash)
        {
            let mut existing = self.entries.remove(pos);
            existing.updated_at = now;
            existing.copy_count = existing.copy_count.saturating_add(1);
            let id = existing.id.clone();
            let fname = existing
                .image
                .as_ref()
                .map(|i| i.file_name.clone())
                .unwrap_or_default();
            self.entries.insert(0, existing);
            self.sort_and_prune();
            return Ok(Some((id, fname, false)));
        }

        let Some(img_dir) = Self::images_dir() else {
            return Err("No images directory".to_string());
        };
        fs::create_dir_all(&img_dir).map_err(|e| e.to_string())?;

        let file_name = format!("{hash}.png");
        let full_path = img_dir.join(&file_name);
        let mut png_buf = Vec::new();
        PngEncoder::new(&mut png_buf)
            .write_image(
                rgba_bytes,
                width as u32,
                height as u32,
                ExtendedColorType::Rgba8,
            )
            .map_err(|e| e.to_string())?;
        fs::write(&full_path, &png_buf).map_err(|e| e.to_string())?;

        let entry =
            model::make_image_entry(hash, file_name.clone(), width, height, png_buf.len(), now);
        let id = entry.id.clone();
        self.entries.insert(0, entry);
        self.sort_and_prune();
        Ok(Some((id, file_name, true)))
    }

    pub fn set_image_ocr_text(&mut self, id: &str, text: String) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        let Some(ref mut img) = entry.image else {
            return false;
        };
        let cleaned = text.trim().to_string();
        if cleaned.is_empty() {
            img.ocr_text = None;
        } else {
            img.ocr_text = Some(cleaned);
        }
        true
    }

    pub fn update_entry_content(
        &mut self,
        id: &str,
        new_content: String,
        now: DateTime<Utc>,
    ) -> bool {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| e.id == id && e.image.is_none())
        else {
            return false;
        };
        if new_content.trim().is_empty() {
            return false;
        }
        entry.hash = model::content_hash(&new_content);
        entry.secret_kinds = secrets::detect_secret_kinds(&new_content);
        entry.category = model::classify_content(&new_content, &entry.secret_kinds);
        entry.content = new_content;
        entry.updated_at = now;
        self.sort_and_prune();
        true
    }

    pub fn toggle_pin(&mut self, id: &str) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.pinned = !entry.pinned;
        }
        self.sort_and_prune();
    }

    pub fn delete_entry(&mut self, id: &str) -> Option<String> {
        let mut removed_files = Vec::new();
        self.entries.retain(|e| {
            if e.id == id {
                if let Some(ref img) = e.image {
                    removed_files.push(img.file_name.clone());
                }
                false
            } else {
                true
            }
        });
        let first = removed_files.first().cloned();
        Self::remove_orphan_images(removed_files);
        first
    }

    pub fn clear_unpinned(&mut self) -> Vec<String> {
        let mut removed_files = Vec::new();
        self.entries.retain(|e| {
            if e.pinned {
                true
            } else {
                if let Some(ref img) = e.image {
                    removed_files.push(img.file_name.clone());
                }
                false
            }
        });
        let ret = removed_files.clone();
        Self::remove_orphan_images(removed_files);
        ret
    }

    pub fn sort_and_prune(&mut self) {
        self.entries.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });

        let max_items = self.settings.max_items.max(10);
        let mut kept = Vec::with_capacity(self.entries.len().min(max_items));
        let mut removed_files = Vec::new();
        let mut unpinned_count = 0usize;
        for entry in self.entries.drain(..) {
            if entry.pinned {
                kept.push(entry);
            } else if unpinned_count < max_items {
                unpinned_count += 1;
                kept.push(entry);
            } else if let Some(ref img) = entry.image {
                removed_files.push(img.file_name.clone());
            }
        }
        self.entries = kept;
        Self::remove_orphan_images(removed_files);
    }

    fn remove_orphan_images(names: Vec<String>) {
        for name in names {
            if let Some(p) = Self::image_full_path(&name) {
                let _ = fs::remove_file(p);
            }
        }
    }

    pub fn filtered(&self, category: ClipCategory, query: &str) -> Vec<&ClipEntry> {
        let q = query.trim().to_lowercase();
        self.entries
            .iter()
            .filter(|e| match category {
                ClipCategory::All => true,
                ClipCategory::Pinned => e.pinned,
                other => e.category == other,
            })
            .filter(|e| {
                if q.is_empty() {
                    return true;
                }
                e.content.to_lowercase().contains(&q)
                    || e.image
                        .as_ref()
                        .and_then(|i| i.ocr_text.as_deref())
                        .map(|t| t.to_lowercase().contains(&q))
                        .unwrap_or(false)
                    || e.secret_kinds
                        .iter()
                        .any(|k| k.label().to_lowercase().contains(&q))
            })
            .collect()
    }

    pub fn export_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn import_json(&mut self, raw: &str) -> Result<usize, String> {
        let incoming: ClipStore = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut added = 0usize;
        for entry in incoming.entries {
            if !self.entries.iter().any(|e| e.hash == entry.hash) {
                self.entries.push(entry);
                added += 1;
            }
        }
        self.sort_and_prune();
        Ok(added)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn deduplicates_and_keeps_pinned_during_prune() {
        let mut store = ClipStore::default();
        store.settings.max_items = 10;
        let t0 = Utc::now();

        assert!(store.push_clip("alpha".into(), t0));
        let alpha_id = store.entries[0].id.clone();
        store.toggle_pin(&alpha_id);

        for i in 0..15 {
            store.push_clip(format!("item {i}"), t0 + Duration::seconds(i + 1));
        }

        assert!(store
            .entries
            .iter()
            .any(|e| e.content == "alpha" && e.pinned));
        let unpinned = store.entries.iter().filter(|e| !e.pinned).count();
        assert_eq!(unpinned, 10);

        store.push_clip("item 14".into(), t0 + Duration::seconds(99));
        let item14 = store
            .entries
            .iter()
            .find(|e| e.content == "item 14")
            .unwrap();
        assert_eq!(item14.copy_count, 2);
    }

    #[test]
    fn updates_content_and_reclassifies_secrets() {
        let mut store = ClipStore::default();
        let t0 = Utc::now();
        store.push_clip("hello world".into(), t0);
        let id = store.entries[0].id.clone();
        assert!(store.update_entry_content(
            &id,
            "me@example.com".into(),
            t0 + Duration::seconds(5)
        ));
        assert_eq!(store.entries[0].category, ClipCategory::Secret);
    }

    #[test]
    fn searches_image_ocr_text() {
        let mut store = ClipStore::default();
        let e = model::make_image_entry(
            "deadbeef12345678".into(),
            "deadbeef12345678.png".into(),
            800,
            600,
            2048,
            Utc::now(),
        );
        let id = e.id.clone();
        store.entries.push(e);
        assert!(store.filtered(ClipCategory::All, "fatura").is_empty());
        assert!(store.set_image_ocr_text(&id, "Fatura No: 2026-42".into()));
        assert_eq!(store.filtered(ClipCategory::All, "fatura").len(), 1);
        assert_eq!(store.filtered(ClipCategory::Image, "2026-42").len(), 1);
    }

    #[test]
    fn export_and_import_json_dedupes() {
        let mut a = ClipStore::default();
        a.push_clip("clip one".into(), Utc::now());
        a.push_clip("clip two".into(), Utc::now());
        let json = a.export_json().unwrap();

        let mut b = ClipStore::default();
        b.push_clip("clip one".into(), Utc::now());
        let added = b.import_json(&json).unwrap();
        assert_eq!(added, 1);
        assert_eq!(b.entries.len(), 2);
    }
}
