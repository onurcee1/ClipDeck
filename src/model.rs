use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::secrets::{self, SecretKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClipCategory {
    All,
    Pinned,
    Code,
    Link,
    Image,
    Secret,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    En,
    Tr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageMeta {
    pub file_name: String,
    pub width: usize,
    pub height: usize,
    pub byte_size: usize,
    #[serde(default)]
    pub ocr_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipEntry {
    pub id: String,
    pub hash: String,
    pub content: String,
    #[serde(default)]
    pub image: Option<ImageMeta>,
    pub category: ClipCategory,
    pub pinned: bool,
    pub secret_kinds: Vec<SecretKind>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub copy_count: u32,
}

pub fn default_blacklist_apps() -> Vec<String> {
    [
        "keepass.exe",
        "keepassxc.exe",
        "bitwarden.exe",
        "1password.exe",
        "lastpass.exe",
        "dashlane.exe",
        "enpass.exe",
        "protonpass.exe",
        "roboform.exe",
        "nordpass.exe",
        "keeperpasswordmanager.exe",
        "authy.exe",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

pub fn normalize_app_token(raw: &str) -> String {
    let trimmed = raw.trim().to_lowercase();
    let base = trimmed.rsplit(['\\', '/']).next().unwrap_or(&trimmed);
    base.strip_suffix(".exe").unwrap_or(base).to_string()
}

pub fn is_blacklisted_process(exe_name_or_path: &str, blacklist: &[String]) -> bool {
    let needle = normalize_app_token(exe_name_or_path);
    if needle.is_empty() {
        return false;
    }
    blacklist
        .iter()
        .map(|entry| normalize_app_token(entry))
        .any(|blocked| !blocked.is_empty() && blocked == needle)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub language: Language,
    pub max_items: usize,
    pub skip_secrets: bool,
    pub auto_mask_preview: bool,
    pub close_to_tray: bool,
    pub autostart: bool,
    pub capture_images: bool,
    pub honor_clipboard_privacy: bool,
    pub blacklist_apps: Vec<String>,
    pub auto_paste_on_enter: bool,
    pub auto_ocr_images: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            language: Language::En,
            max_items: 250,
            skip_secrets: false,
            auto_mask_preview: true,
            close_to_tray: true,
            autostart: false,
            capture_images: true,
            honor_clipboard_privacy: true,
            blacklist_apps: default_blacklist_apps(),
            auto_paste_on_enter: true,
            auto_ocr_images: true,
        }
    }
}

pub fn bytes_hash(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(16);
    for b in &digest[..8] {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub fn content_hash(text: &str) -> String {
    bytes_hash(text.as_bytes())
}

pub fn classify_content(text: &str, secret_kinds: &[SecretKind]) -> ClipCategory {
    if !secret_kinds.is_empty() {
        return ClipCategory::Secret;
    }
    let trimmed = text.trim();
    if is_url(trimmed) {
        return ClipCategory::Link;
    }
    if looks_like_code(trimmed) {
        return ClipCategory::Code;
    }
    ClipCategory::Text
}

pub fn is_url(text: &str) -> bool {
    if text.contains('\n') || text.contains(' ') {
        return false;
    }
    text.starts_with("https://") || text.starts_with("http://")
}

pub fn looks_like_code(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.len() < 8 {
        return false;
    }
    if ((trimmed.starts_with('{') && trimmed.ends_with('}'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']')))
        && serde_json::from_str::<serde_json::Value>(trimmed).is_ok()
    {
        return true;
    }
    let markers = [
        "fn ",
        "let mut ",
        "impl ",
        "pub struct ",
        "def ",
        "import ",
        "export ",
        "const ",
        "function ",
        "=>",
        "SELECT ",
        "INSERT ",
        "UPDATE ",
        "CREATE TABLE",
        "#!/",
        "```",
        "class ",
        "return ",
        "async ",
        "await ",
    ];
    let mut score = 0;
    for m in markers {
        if trimmed.contains(m) {
            score += 1;
        }
    }
    let has_braces = trimmed.contains('{') && trimmed.contains('}');
    let has_semicolons = trimmed.matches(';').count() >= 2;
    score >= 2 || (score >= 1 && (has_braces || has_semicolons))
}

pub fn make_entry(content: String, now: DateTime<Utc>) -> ClipEntry {
    let hash = content_hash(&content);
    let secret_kinds = secrets::detect_secret_kinds(&content);
    let category = classify_content(&content, &secret_kinds);
    ClipEntry {
        id: format!("{}-{}", now.timestamp_millis(), &hash[..6]),
        hash,
        content,
        image: None,
        category,
        pinned: false,
        secret_kinds,
        created_at: now,
        updated_at: now,
        copy_count: 1,
    }
}

pub fn make_image_entry(
    hash: String,
    file_name: String,
    width: usize,
    height: usize,
    byte_size: usize,
    now: DateTime<Utc>,
) -> ClipEntry {
    ClipEntry {
        id: format!("img-{}-{}", now.timestamp_millis(), &hash[..6]),
        hash,
        content: format!("Screenshot {width}×{height} ({})", format_bytes(byte_size)),
        image: Some(ImageMeta {
            file_name,
            width,
            height,
            byte_size,
            ocr_text: None,
        }),
        category: ClipCategory::Image,
        pinned: false,
        secret_kinds: Vec::new(),
        created_at: now,
        updated_at: now,
        copy_count: 1,
    }
}

pub fn format_bytes(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}

pub fn single_line_preview(text: &str, max_chars: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

pub fn format_relative_age(ts: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let secs = (now - ts).num_seconds().max(0);
    if secs < 5 {
        "now".to_string()
    } else if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else if secs < 86400 {
        format!("{}h", secs / 3600)
    } else {
        format!("{}d", secs / 86400)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_links_code_json_and_text() {
        assert_eq!(
            classify_content("https://github.com/onurcee1/ClipDeck", &[]),
            ClipCategory::Link
        );
        assert_eq!(
            classify_content("{\"name\":\"ClipDeck\",\"fast\":true}", &[]),
            ClipCategory::Code
        );
        assert_eq!(
            classify_content("fn main() {\n    println!(\"hi\");\n}", &[]),
            ClipCategory::Code
        );
        assert_eq!(
            classify_content("Meeting notes for tomorrow", &[]),
            ClipCategory::Text
        );
        assert_eq!(
            classify_content("https://a.com", &[SecretKind::ApiKey]),
            ClipCategory::Secret
        );
    }

    #[test]
    fn formats_bytes_and_image_entry() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(4096), "4 KB");
        assert_eq!(format_bytes(2_500_000), "2.4 MB");
        let e = make_image_entry(
            "abcdef1234567890".into(),
            "abcdef1234567890.png".into(),
            1920,
            1080,
            120_000,
            Utc::now(),
        );
        assert_eq!(e.category, ClipCategory::Image);
        assert!(e.image.is_some());
        assert!(e.image.unwrap().ocr_text.is_none());
    }

    #[test]
    fn matches_blacklisted_password_managers() {
        let bl = default_blacklist_apps();
        assert!(is_blacklisted_process(
            r"C:\Program Files\KeePassXC\KeePassXC.exe",
            &bl
        ));
        assert!(is_blacklisted_process("bitwarden", &bl));
        assert!(is_blacklisted_process("1Password.EXE", &bl));
        assert!(!is_blacklisted_process("notepad.exe", &bl));
        assert!(!is_blacklisted_process("", &bl));
    }
}
