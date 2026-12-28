use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::model::{self, AppSettings, ClipCategory, ClipEntry};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ClipStore {
    pub entries: Vec<ClipEntry>,
    pub settings: AppSettings,
}

impl ClipStore {
    pub fn data_path() -> Option<PathBuf> {
        let dirs = ProjectDirs::from("io", "onurcee1", "ClipDeck")?;
        Some(dirs.data_local_dir().join("history.json"))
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

    /// Inserts a newly copied clip, deduplicating identical hashes by bumping to top.
    /// Returns true if history changed.
    pub fn push_clip(&mut self, content: String, now: DateTime<Utc>) -> bool {
        if content.trim().is_empty() {
            return false;
        }
        let candidate = model::make_entry(content, now);
        if self.settings.skip_secrets && candidate.category == ClipCategory::Secret {
            return false;
        }

        if let Some(pos) = self.entries.iter().position(|e| e.hash == candidate.hash) {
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

    pub fn toggle_pin(&mut self, id: &str) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.pinned = !entry.pinned;
        }
        self.sort_and_prune();
    }

    pub fn delete_entry(&mut self, id: &str) {
        self.entries.retain(|e| e.id != id);
    }

    pub fn clear_unpinned(&mut self) {
        self.entries.retain(|e| e.pinned);
    }

    pub fn sort_and_prune(&mut self) {
        self.entries.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });

        let max_items = self.settings.max_items.max(10);
        let mut kept = Vec::with_capacity(self.entries.len().min(max_items));
        let mut unpinned_count = 0usize;
        for entry in self.entries.drain(..) {
            if entry.pinned {
                kept.push(entry);
            } else if unpinned_count < max_items {
                unpinned_count += 1;
                kept.push(entry);
            }
        }
        self.entries = kept;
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
                    || e.secret_kinds
                        .iter()
                        .any(|k| k.label().to_lowercase().contains(&q))
            })
            .collect()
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

        assert!(store.entries.iter().any(|e| e.content == "alpha" && e.pinned));
        let unpinned = store.entries.iter().filter(|e| !e.pinned).count();
        assert_eq!(unpinned, 10);

        store.push_clip("item 14".into(), t0 + Duration::seconds(99));
        let item14 = store.entries.iter().find(|e| e.content == "item 14").unwrap();
        assert_eq!(item14.copy_count, 2);
    }
}
