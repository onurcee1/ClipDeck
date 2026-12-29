use std::collections::HashSet;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use regex::Regex;
use std::sync::OnceLock;

use crate::model::Language;

pub fn pretty_json(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    serde_json::to_string_pretty(&val).ok()
}

pub fn minify_json(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    serde_json::to_string(&val).ok()
}

pub fn base64_encode(text: &str) -> String {
    B64.encode(text.as_bytes())
}

pub fn base64_decode(text: &str) -> Option<String> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return None;
    }
    let bytes = B64.decode(compact.as_bytes()).ok()?;
    String::from_utf8(bytes).ok()
}

pub fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn url_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
                let val = u8::from_str_radix(hex, 16).ok()?;
                out.push(val);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

pub fn normalize_plain_text(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn to_upper(text: &str, lang: Language) -> String {
    if lang == Language::Tr {
        text.replace('i', "İ").replace('ı', "I").to_uppercase()
    } else {
        text.to_uppercase()
    }
}

pub fn to_lower(text: &str, lang: Language) -> String {
    if lang == Language::Tr {
        text.replace('İ', "i").replace('I', "ı").to_lowercase()
    } else {
        text.to_lowercase()
    }
}

pub fn sort_lines(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.sort_by_key(|l| l.to_lowercase());
    lines.join("\n")
}

pub fn dedupe_lines(text: &str) -> String {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in text.lines() {
        if seen.insert(line) {
            out.push(line);
        }
    }
    out.join("\n")
}

/// Converts Markdown formatting (`**bold**`, `# heading`, `[label](url)`, inline `` `code` ``)
/// into clean readable plain text.
pub fn strip_markdown(text: &str) -> String {
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    static HEAD_RE: OnceLock<Regex> = OnceLock::new();
    static BOLD_RE: OnceLock<Regex> = OnceLock::new();
    static FENCE_RE: OnceLock<Regex> = OnceLock::new();
    static CODE_RE: OnceLock<Regex> = OnceLock::new();

    let link_re = LINK_RE.get_or_init(|| Regex::new(r"\[([^\]]+)\]\([^)]+\)").unwrap());
    let head_re = HEAD_RE.get_or_init(|| Regex::new(r"(?m)^\s{0,3}#{1,6}\s+").unwrap());
    let bold_re =
        BOLD_RE.get_or_init(|| Regex::new(r"(\*\*|__|\*|_)([^\n*_]+)(\*\*|__|[*_])").unwrap());
    let fence_re = FENCE_RE.get_or_init(|| Regex::new(r"(?m)^```[a-zA-Z0-9_+#-]*\s*$").unwrap());
    let code_re = CODE_RE.get_or_init(|| Regex::new(r"`([^`]+)`").unwrap());

    let s = fence_re.replace_all(text, "");
    let s = head_re.replace_all(&s, "");
    let s = link_re.replace_all(&s, "$1");
    let s = bold_re.replace_all(&s, "$2");
    let s = code_re.replace_all(&s, "$1");
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_base64_and_url_roundtrip() {
        let raw = r#"{"a":1,"b":[2,3]}"#;
        let pretty = pretty_json(raw).unwrap();
        assert!(pretty.contains("\n  \"a\": 1"));
        assert_eq!(minify_json(&pretty).unwrap(), raw);

        let b64 = base64_encode("Merhaba ClipDeck!");
        assert_eq!(base64_decode(&b64).unwrap(), "Merhaba ClipDeck!");

        let enc = url_encode("hello world & tr=ışık");
        assert_eq!(url_decode(&enc).unwrap(), "hello world & tr=ışık");
    }

    #[test]
    fn turkish_case_and_line_helpers() {
        assert_eq!(to_upper("istanbul ılık", Language::Tr), "İSTANBUL ILIK");
        assert_eq!(to_lower("İSTANBUL ILIK", Language::Tr), "istanbul ılık");
        assert_eq!(sort_lines("zebra\nApple\nbanana"), "Apple\nbanana\nzebra");
        assert_eq!(dedupe_lines("a\nb\na\nc\nb"), "a\nb\nc");
    }

    #[test]
    fn strips_markdown_cleanly() {
        let md = "## Title\nRead **bold** and [docs](https://example.com) with `cargo test`.";
        assert_eq!(
            strip_markdown(md),
            "Title\nRead bold and docs with cargo test."
        );
    }
}
