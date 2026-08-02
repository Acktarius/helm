//! Best-effort window-local syntax spans for a short extension list.

use super::text::TextLine;

/// Span kind (advisory; no theme).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxKind {
    Keyword,
    Comment,
    String,
}

/// Byte offsets into the **concatenated window text** (lines joined with `\n`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxSpan {
    pub start: usize,
    pub end: usize,
    pub kind: SyntaxKind,
}

/// Produce spans for known extensions; empty for unknown / unsupported.
pub(super) fn spans_for_window(extension: &str, lines: &[TextLine]) -> Vec<SyntaxSpan> {
    let keywords = keywords_for_ext(extension);
    if keywords.is_empty() && !matches!(extension, "md" | "markdown") {
        return Vec::new();
    }

    let mut joined = String::new();
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            joined.push('\n');
        }
        joined.push_str(&line.text);
    }

    let mut spans = Vec::new();

    // Line comments: // or # (python/toml) or <!-- for md (simple).
    match extension {
        "rs" | "js" | "ts" | "json" => scan_line_comments(&joined, "//", &mut spans),
        "py" | "toml" => scan_line_comments(&joined, "#", &mut spans),
        "md" | "markdown" => scan_md_headings(&joined, &mut spans),
        _ => {}
    }

    // Double-quoted strings (best-effort, no escapes across lines).
    if matches!(extension, "rs" | "py" | "js" | "ts" | "json" | "toml") {
        scan_double_quoted_strings(&joined, &mut spans);
    }

    for kw in keywords {
        scan_keywords(&joined, kw, &mut spans);
    }

    spans.sort_by_key(|s| (s.start, s.end));
    spans
}

fn keywords_for_ext(ext: &str) -> &'static [&'static str] {
    match ext {
        "rs" => &[
            "fn", "let", "mut", "pub", "struct", "enum", "impl", "use", "mod", "const", "if",
            "else", "match", "return", "self", "Self", "crate", "async", "await", "for", "while",
            "loop", "in", "ref", "type", "where", "trait",
        ],
        "py" => &[
            "def", "class", "return", "import", "from", "as", "if", "elif", "else", "for", "while",
            "with", "try", "except", "finally", "yield", "lambda", "pass", "raise", "True",
            "False", "None", "and", "or", "not", "in", "is", "async", "await",
        ],
        "js" | "ts" => &[
            "function",
            "const",
            "let",
            "var",
            "return",
            "class",
            "if",
            "else",
            "for",
            "while",
            "switch",
            "case",
            "break",
            "continue",
            "import",
            "export",
            "from",
            "async",
            "await",
            "new",
            "typeof",
            "instanceof",
            "true",
            "false",
            "null",
            "undefined",
        ],
        "json" => &["true", "false", "null"],
        "toml" => &["true", "false"],
        "md" | "markdown" => &[],
        _ => &[],
    }
}

fn scan_line_comments(text: &str, marker: &str, out: &mut Vec<SyntaxSpan>) {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut line_start = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            line_start = i + 1;
            i += 1;
            continue;
        }
        if i == line_start || (i > 0 && bytes[i - 1] == b'\n') {
            // fall through
        }
        if text[i..].starts_with(marker) {
            let end = text[i..].find('\n').map(|p| i + p).unwrap_or(text.len());
            out.push(SyntaxSpan {
                start: i,
                end,
                kind: SyntaxKind::Comment,
            });
            i = end;
            continue;
        }
        i += 1;
    }
}

fn scan_md_headings(text: &str, out: &mut Vec<SyntaxSpan>) {
    let mut offset = 0usize;
    for line in text.split('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            let lead = line.len() - trimmed.len();
            out.push(SyntaxSpan {
                start: offset + lead,
                end: offset + line.len(),
                kind: SyntaxKind::Keyword,
            });
        }
        offset += line.len() + 1; // +1 for '\n' (last line may overshoot — fine)
    }
}

fn scan_double_quoted_strings(text: &str, out: &mut Vec<SyntaxSpan>) {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    out.push(SyntaxSpan {
                        start,
                        end: i,
                        kind: SyntaxKind::String,
                    });
                    break;
                }
                if bytes[i] == b'\n' {
                    break;
                }
                i += 1;
            }
        } else {
            i += 1;
        }
    }
}

fn scan_keywords(text: &str, keyword: &str, out: &mut Vec<SyntaxSpan>) {
    let bytes = text.as_bytes();
    let kw = keyword.as_bytes();
    if kw.is_empty() {
        return;
    }
    let mut i = 0usize;
    while i + kw.len() <= bytes.len() {
        if &bytes[i..i + kw.len()] == kw && is_ident_boundary(bytes, i, kw.len()) {
            // Skip if already inside a comment/string span (simple overlap check).
            let start = i;
            let end = i + kw.len();
            let overlaps = out.iter().any(|s| {
                matches!(s.kind, SyntaxKind::Comment | SyntaxKind::String)
                    && start < s.end
                    && end > s.start
            });
            if !overlaps {
                out.push(SyntaxSpan {
                    start,
                    end,
                    kind: SyntaxKind::Keyword,
                });
            }
            i = end;
        } else {
            i += 1;
        }
    }
}

fn is_ident_boundary(bytes: &[u8], start: usize, len: usize) -> bool {
    let before_ok = start == 0 || !is_ident_byte(bytes[start - 1]);
    let after = start + len;
    let after_ok = after >= bytes.len() || !is_ident_byte(bytes[after]);
    before_ok && after_ok
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}
