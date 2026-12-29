use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SecretKind {
    PrivateKey,
    ApiKey,
    Jwt,
    DbUrl,
    Iban,
    Tckn,
    Email,
}

impl SecretKind {
    pub fn placeholder_prefix(self) -> &'static str {
        match self {
            SecretKind::PrivateKey => "PRIVATE_KEY",
            SecretKind::ApiKey => "API_KEY",
            SecretKind::Jwt => "JWT",
            SecretKind::DbUrl => "DB_URL",
            SecretKind::Iban => "IBAN",
            SecretKind::Tckn => "TCKN",
            SecretKind::Email => "EMAIL",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SecretKind::PrivateKey => "KEY",
            SecretKind::ApiKey => "TOKEN",
            SecretKind::Jwt => "JWT",
            SecretKind::DbUrl => "DB",
            SecretKind::Iban => "IBAN",
            SecretKind::Tckn => "TCKN",
            SecretKind::Email => "EMAIL",
        }
    }
}

struct Rule {
    kind: SecretKind,
    regex: Regex,
    validator: Option<fn(&str) -> bool>,
}

fn rules() -> &'static [Rule] {
    static RULES: OnceLock<Vec<Rule>> = OnceLock::new();
    RULES.get_or_init(|| {
        vec![
            Rule {
                kind: SecretKind::PrivateKey,
                regex: Regex::new(
                    r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
                )
                .unwrap(),
                validator: None,
            },
            Rule {
                kind: SecretKind::DbUrl,
                regex: Regex::new(
                    r"(?i)\b(?:postgres(?:ql)?|mysql|mariadb|mongodb(?:\+srv)?|rediss?)://[^\s:/]+:[^\s/@]+@[^\s]+",
                )
                .unwrap(),
                validator: None,
            },
            Rule {
                kind: SecretKind::Jwt,
                regex: Regex::new(r"\beyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\b")
                    .unwrap(),
                validator: None,
            },
            Rule {
                kind: SecretKind::ApiKey,
                regex: Regex::new(
                    r"\b(?:sk-(?:proj-|ant-)?[A-Za-z0-9_-]{20,}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{22,}|AKIA[0-9A-Z]{16}|xox[baprs]-[A-Za-z0-9-]{16,}|AIza[0-9A-Za-z_-]{30,}|rk_live_[A-Za-z0-9]{20,}|sk_live_[A-Za-z0-9]{20,}|pk_live_[A-Za-z0-9]{20,})\b",
                )
                .unwrap(),
                validator: None,
            },
            Rule {
                kind: SecretKind::Iban,
                regex: Regex::new(r"\bTR\d{2}(?:\s?\d{4}){5}\s?\d{2}\b|\b[A-Z]{2}\d{2}(?:\s?[A-Z0-9]{4}){3,7}\s?[A-Z0-9]{1,4}\b")
                    .unwrap(),
                validator: Some(is_plausible_iban),
            },
            Rule {
                kind: SecretKind::Email,
                regex: Regex::new(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b").unwrap(),
                validator: None,
            },
            Rule {
                kind: SecretKind::Tckn,
                regex: Regex::new(r"\b[1-9]\d{10}\b").unwrap(),
                validator: Some(is_valid_tckn),
            },
        ]
    })
}

fn is_plausible_iban(raw: &str) -> bool {
    let compact: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if let Some(rest) = compact.strip_prefix("TR") {
        return compact.len() == 26 && rest.chars().all(|c| c.is_ascii_digit());
    }
    compact.len() >= 15 && compact.len() <= 34 && compact[2..4].chars().all(|c| c.is_ascii_digit())
}

/// Validates Turkish Republic Identity Number (TCKN) using official mod-10 / mod-11 checksums.
pub fn is_valid_tckn(raw: &str) -> bool {
    let digits: Vec<u32> = raw.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.len() != 11 || digits[0] == 0 {
        return false;
    }
    let odd_sum: u32 = digits[0] + digits[2] + digits[4] + digits[6] + digits[8];
    let even_sum: u32 = digits[1] + digits[3] + digits[5] + digits[7];
    let d10 = ((odd_sum * 7) + (even_sum * 9)) % 10;
    if d10 != digits[9] {
        return false;
    }
    let first_ten: u32 = digits[..10].iter().sum();
    (first_ten % 10) == digits[10]
}

#[derive(Debug, Clone)]
pub struct MaskResult {
    pub masked: String,
    pub count: usize,
}

pub fn detect_secret_kinds(text: &str) -> Vec<SecretKind> {
    let mut found = Vec::new();
    // Run rules in priority order on a scrubbed copy so higher-priority matches
    // (e.g. `postgres://user:pass@host`) do not trigger false-positive Email hits.
    let mut scrubbed = text.to_string();
    for rule in rules() {
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for m in rule.regex.find_iter(&scrubbed) {
            if let Some(check) = rule.validator {
                if !check(m.as_str()) {
                    continue;
                }
            }
            if !found.contains(&rule.kind) {
                found.push(rule.kind);
            }
            ranges.push((m.start(), m.end()));
        }
        for (start, end) in ranges.into_iter().rev() {
            scrubbed.replace_range(start..end, " ");
        }
    }
    found.sort();
    found
}

/// Returns non-overlapping byte ranges `(start, end, SecretKind)` in original text
/// for inline red/amber highlighting inside the preview viewer.
pub fn find_secret_ranges(text: &str) -> Vec<(usize, usize, SecretKind)> {
    let mut out: Vec<(usize, usize, SecretKind)> = Vec::new();
    for rule in rules() {
        for m in rule.regex.find_iter(text) {
            let val = m.as_str();
            if val.starts_with('[') && val.ends_with(']') {
                continue;
            }
            if let Some(check) = rule.validator {
                if !check(val) {
                    continue;
                }
            }
            let overlaps = out.iter().any(|&(s, e, _)| m.start() < e && m.end() > s);
            if !overlaps {
                out.push((m.start(), m.end(), rule.kind));
            }
        }
    }
    out.sort_by_key(|&(s, _, _)| s);
    out
}

/// Replaces detected secrets/PII with stable indexed placeholders like `[API_KEY_1]`.
/// Same secret repeated in the same clip reuses the exact same placeholder.
pub fn mask_text(text: &str) -> MaskResult {
    let mut out = text.to_string();
    let mut counters: HashMap<SecretKind, usize> = HashMap::new();
    let mut mapping: HashMap<String, String> = HashMap::new();
    let mut total = 0usize;

    for rule in rules() {
        let mut replacements: Vec<(usize, usize, String)> = Vec::new();
        for m in rule.regex.find_iter(&out) {
            let val = m.as_str();
            if val.starts_with('[') && val.ends_with(']') {
                continue;
            }
            if let Some(check) = rule.validator {
                if !check(val) {
                    continue;
                }
            }
            let placeholder = if let Some(existing) = mapping.get(val) {
                existing.clone()
            } else {
                let n = counters.entry(rule.kind).or_insert(0);
                *n += 1;
                let ph = format!("[{}_{}]", rule.kind.placeholder_prefix(), *n);
                mapping.insert(val.to_string(), ph.clone());
                total += 1;
                ph
            };
            replacements.push((m.start(), m.end(), placeholder));
        }

        // Apply backwards so byte offsets stay valid
        for (start, end, rep) in replacements.into_iter().rev() {
            out.replace_range(start..end, &rep);
        }
    }

    MaskResult {
        masked: out,
        count: total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_tckn_checksum() {
        // Known mathematically valid TCKN test number: 10000000146
        assert!(is_valid_tckn("10000000146"));
        assert!(!is_valid_tckn("10000000147"));
        assert!(!is_valid_tckn("01234567890"));
    }

    #[test]
    fn masks_api_keys_emails_iban_and_tckn_stably() {
        let sample = "Key sk-proj-abcdefghijklmnopqrstuvwxyz123456 and repeat sk-proj-abcdefghijklmnopqrstuvwxyz123456 email me@example.com id 10000000146 iban TR330006100519786457841326";
        let res = mask_text(sample);
        assert_eq!(res.count, 4);
        assert_eq!(res.masked.matches("[API_KEY_1]").count(), 2);
        assert!(res.masked.contains("[EMAIL_1]"));
        assert!(res.masked.contains("[TCKN_1]"));
        assert!(res.masked.contains("[IBAN_1]"));
        assert!(!res.masked.contains("sk-proj-"));
        assert!(!res.masked.contains("10000000146"));
    }

    #[test]
    fn masks_db_url_and_ignores_plain_text() {
        let db = "postgres://admin:supersecret@db.internal:5432/prod";
        assert_eq!(detect_secret_kinds(db), vec![SecretKind::DbUrl]);
        assert!(mask_text(db).masked.contains("[DB_URL_1]"));
        assert!(detect_secret_kinds("Just a normal clipboard note 12345678901").is_empty());
    }
}
