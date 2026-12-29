use eframe::egui::{self, text::LayoutJob, Color32, FontId, TextFormat};

use crate::model::ClipCategory;
use crate::secrets;
use crate::ui_theme::Palette;

#[derive(Clone, Copy)]
struct SyntaxColors {
    normal: Color32,
    keyword: Color32,
    string: Color32,
    number: Color32,
    comment: Color32,
    secret_fg: Color32,
    secret_bg: Color32,
    placeholder_fg: Color32,
    placeholder_bg: Color32,
}

impl SyntaxColors {
    fn from_palette(pal: &Palette, dark: bool) -> Self {
        if dark {
            Self {
                normal: pal.text,
                keyword: Color32::from_rgb(125, 211, 252),
                string: Color32::from_rgb(134, 239, 172),
                number: Color32::from_rgb(253, 186, 116),
                comment: Color32::from_rgb(113, 126, 145),
                secret_fg: Color32::from_rgb(254, 202, 202),
                secret_bg: Color32::from_rgba_unmultiplied(239, 68, 68, 68),
                placeholder_fg: Color32::from_rgb(253, 230, 138),
                placeholder_bg: Color32::from_rgba_unmultiplied(245, 158, 11, 56),
            }
        } else {
            Self {
                normal: pal.text,
                keyword: Color32::from_rgb(3, 105, 161),
                string: Color32::from_rgb(21, 128, 61),
                number: Color32::from_rgb(194, 65, 12),
                comment: Color32::from_rgb(115, 125, 140),
                secret_fg: Color32::from_rgb(153, 27, 27),
                secret_bg: Color32::from_rgba_unmultiplied(239, 68, 68, 36),
                placeholder_fg: Color32::from_rgb(146, 64, 14),
                placeholder_bg: Color32::from_rgba_unmultiplied(245, 158, 11, 42),
            }
        }
    }
}

fn fmt(font: &FontId, color: Color32, bg: Color32) -> TextFormat {
    TextFormat {
        font_id: font.clone(),
        color,
        background: bg,
        ..Default::default()
    }
}

/// Builds a fast colored `LayoutJob` for code, JSON, masked placeholders,
/// and live revealed secrets/PII.
pub fn build_layout_job(
    text: &str,
    category: ClipCategory,
    pal: &Palette,
    dark: bool,
    is_masked_view: bool,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let colors = SyntaxColors::from_palette(pal, dark);
    let font = FontId::monospace(12.5);

    if is_masked_view {
        append_with_placeholders(&mut job, text, &font, &colors);
        return job;
    }

    if category == ClipCategory::Secret {
        let ranges = secrets::find_secret_ranges(text);
        let mut cursor = 0usize;
        for (start, end, _) in ranges {
            if start > cursor {
                job.append(
                    &text[cursor..start],
                    0.0,
                    fmt(&font, colors.normal, Color32::TRANSPARENT),
                );
            }
            job.append(
                &text[start..end],
                0.0,
                fmt(&font, colors.secret_fg, colors.secret_bg),
            );
            cursor = end;
        }
        if cursor < text.len() {
            job.append(
                &text[cursor..],
                0.0,
                fmt(&font, colors.normal, Color32::TRANSPARENT),
            );
        }
        return job;
    }

    if category == ClipCategory::Code {
        append_code_highlighted(&mut job, text, &font, &colors);
        return job;
    }

    if category == ClipCategory::Link {
        job.append(text, 0.0, fmt(&font, pal.link_color, Color32::TRANSPARENT));
        return job;
    }

    job.append(text, 0.0, fmt(&font, colors.normal, Color32::TRANSPARENT));
    job
}

fn append_with_placeholders(job: &mut LayoutJob, text: &str, font: &FontId, c: &SyntaxColors) {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut plain_start = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            if let Some(rel_end) = text[i..].find(']') {
                let candidate = &text[i + 1..i + rel_end];
                let is_ph = [
                    "API_KEY_",
                    "PRIVATE_KEY_",
                    "JWT_",
                    "DB_URL_",
                    "IBAN_",
                    "TCKN_",
                    "EMAIL_",
                ]
                .iter()
                .any(|p| candidate.starts_with(p));
                if is_ph {
                    if i > plain_start {
                        job.append(
                            &text[plain_start..i],
                            0.0,
                            fmt(font, c.normal, Color32::TRANSPARENT),
                        );
                    }
                    let end = i + rel_end + 1;
                    job.append(
                        &text[i..end],
                        0.0,
                        fmt(font, c.placeholder_fg, c.placeholder_bg),
                    );
                    i = end;
                    plain_start = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    if plain_start < text.len() {
        job.append(
            &text[plain_start..],
            0.0,
            fmt(font, c.normal, Color32::TRANSPARENT),
        );
    }
}

fn append_code_highlighted(job: &mut LayoutJob, text: &str, font: &FontId, c: &SyntaxColors) {
    const KEYWORDS: &[&str] = &[
        "fn", "let", "mut", "pub", "struct", "enum", "impl", "match", "if", "else", "for", "while",
        "loop", "return", "use", "mod", "async", "await", "const", "function", "import", "export",
        "from", "class", "def", "try", "catch", "true", "false", "null", "None", "Some", "Ok",
        "Err", "SELECT", "FROM", "WHERE", "INSERT", "UPDATE", "DELETE", "CREATE", "TABLE",
    ];

    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            job.append("\n", 0.0, fmt(font, c.normal, Color32::TRANSPARENT));
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with("# ") || trimmed.starts_with("-- ") {
            job.append(line, 0.0, fmt(font, c.comment, Color32::TRANSPARENT));
            continue;
        }

        let mut chars = line.char_indices().peekable();
        while let Some((idx, ch)) = chars.next() {
            if ch == '"' || ch == '\'' {
                let quote = ch;
                let mut end = idx + ch.len_utf8();
                let mut escaped = false;
                for (j, cj) in chars.by_ref() {
                    end = j + cj.len_utf8();
                    if escaped {
                        escaped = false;
                    } else if cj == '\\' {
                        escaped = true;
                    } else if cj == quote {
                        break;
                    }
                }
                job.append(
                    &line[idx..end],
                    0.0,
                    fmt(font, c.string, Color32::TRANSPARENT),
                );
            } else if ch.is_ascii_digit() {
                let mut end = idx + 1;
                while let Some(&(j, cj)) = chars.peek() {
                    if cj.is_ascii_digit() || cj == '.' {
                        end = j + 1;
                        chars.next();
                    } else {
                        break;
                    }
                }
                job.append(
                    &line[idx..end],
                    0.0,
                    fmt(font, c.number, Color32::TRANSPARENT),
                );
            } else if ch.is_ascii_alphabetic() || ch == '_' {
                let mut end = idx + ch.len_utf8();
                while let Some(&(j, cj)) = chars.peek() {
                    if cj.is_ascii_alphanumeric() || cj == '_' {
                        end = j + cj.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                }
                let word = &line[idx..end];
                let col = if KEYWORDS.contains(&word) {
                    c.keyword
                } else {
                    c.normal
                };
                job.append(word, 0.0, fmt(font, col, Color32::TRANSPARENT));
            } else {
                let end = idx + ch.len_utf8();
                job.append(
                    &line[idx..end],
                    0.0,
                    fmt(font, c.normal, Color32::TRANSPARENT),
                );
            }
        }
    }
}

pub fn render_highlighted_text(
    ui: &mut egui::Ui,
    text: &str,
    category: ClipCategory,
    pal: &Palette,
    dark: bool,
    is_masked_view: bool,
) {
    let job = build_layout_job(text, category, pal, dark, is_masked_view);
    ui.add(egui::Label::new(job).selectable(true).wrap());
}
