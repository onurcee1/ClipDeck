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
pub struct ClipEntry {
    pub id: String,
    pub hash: String,
    pub content: String,
    pub category: ClipCategory,
    pub pinned: bool,
    pub secret_kinds: Vec<SecretKind>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub copy_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub language: Language,
    pub max_items: usize,
    pub skip_secrets: bool,
    pub auto_mask_preview: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            language: Language::En,
            max_items: 250,
            skip_secrets: false,
            auto_mask_preview: true,
        }
    }
}

pub fn content_hash(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(16);
    for b in &digest[..8] {
        out.push_str(&format!("{b:02x}"));
    }
    out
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
    // Valid JSON object or array
    if (trimmed.starts_with('{') && trimmed.ends_with('}'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']'))
    {
        if serde_json::from_str::<serde_json::Value>(trimmed).is_ok() {
            return true;
        }
    }
    let markers = [
        "fn ", "let mut ", "impl ", "pub struct ", "def ", "import ", "export ",
        "const ", "function ", "=>", "SELECT ", "INSERT ", "UPDATE ", "CREATE TABLE",
        "#!/", "```", "class ", "return ", "async ", "await ",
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
        category,
        pinned: false,
        secret_kinds,
        created_at: now,
        updated_at: now,
        copy_count: 1,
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

pub fn try_pretty_json(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    serde_json::to_string_pretty(&val).ok()
}

pub fn normalize_plain_text(text: &str) -> String {
    text.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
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
        assert_eq!(classify_content("https://github.com/onurcee1/ClipDeck", &[]), ClipCategory::Link);
        assert_eq!(classify_content("{\"name\":\"ClipDeck\",\"fast\":true}", &[]), ClipCategory::Code);
        assert_eq!(classify_content("fn main() {\n    println!(\"hi\");\n}", &[]), ClipCategory::Code);
        assert_eq!(classify_content("Meeting notes for tomorrow", &[]), ClipCategory::Text);
        assert_eq!(classify_content("https://a.com", &[SecretKind::ApiKey]), ClipCategory::Secret);
    }

    #[test]
    fn formats_pretty_json_and_plain_text() {
        let pretty = try_pretty_json("{\"a\":1,\"b\":[2,3]}").expect("should format json");
        assert!(pretty.contains("\n  \"a\": 1"));
        assert!(try_pretty_json("not json").is_none());
        assert_eq!(normalize_plain_text("  hello  \n\n  world\t! "), "hello world\t!");
    }
}
