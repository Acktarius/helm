//! Best-effort window-local syntax spans for a documented extension list.

use super::text::TextLine;

/// Span kind (advisory; no theme).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxKind {
    Keyword,
    Comment,
    String,
    /// Numeric literal (integer or simple decimal).
    Number,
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

    // Line/block comments, per language family.
    match extension {
        "rs" | "js" | "ts" | "json" | "c" | "h" | "cpp" | "hpp" | "go" | "java" => {
            scan_line_comments(&joined, "//", &mut spans)
        }
        "py" | "toml" | "rb" | "sh" | "yaml" | "yml" => {
            scan_line_comments(&joined, "#", &mut spans)
        }
        "md" | "markdown" => scan_md_headings(&joined, &mut spans),
        "html" | "htm" | "xml" => scan_block_comment(&joined, "<!--", "-->", &mut spans),
        "css" => scan_block_comment(&joined, "/*", "*/", &mut spans),
        "sql" => scan_line_comments(&joined, "--", &mut spans),
        _ => {}
    }

    // Double-quoted strings (best-effort, no escapes across lines).
    if matches!(
        extension,
        "rs" | "py"
            | "js"
            | "ts"
            | "json"
            | "toml"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "go"
            | "java"
            | "rb"
            | "sh"
            | "yaml"
            | "yml"
            | "html"
            | "htm"
            | "css"
            | "xml"
            | "sql"
    ) {
        scan_double_quoted_strings(&joined, &mut spans);
    }

    // Numeric literals — every language with a keyword list (i.e. every
    // supported "code" extension; markdown has none and is skipped).
    if !keywords.is_empty() {
        scan_numbers(&joined, &mut spans);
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
        "c" | "h" => &[
            "int", "char", "float", "double", "void", "if", "else", "for", "while", "do", "switch",
            "case", "break", "continue", "return", "struct", "typedef", "static", "const",
            "sizeof", "enum", "union", "extern", "unsigned", "signed", "long", "short",
        ],
        "cpp" | "hpp" => &[
            "int",
            "char",
            "float",
            "double",
            "void",
            "if",
            "else",
            "for",
            "while",
            "do",
            "switch",
            "case",
            "break",
            "continue",
            "return",
            "struct",
            "typedef",
            "static",
            "const",
            "sizeof",
            "enum",
            "union",
            "extern",
            "unsigned",
            "signed",
            "long",
            "short",
            "class",
            "public",
            "private",
            "protected",
            "namespace",
            "template",
            "new",
            "delete",
            "virtual",
            "using",
            "try",
            "catch",
            "throw",
            "this",
            "nullptr",
            "auto",
            "bool",
            "true",
            "false",
        ],
        "go" => &[
            "func",
            "package",
            "import",
            "var",
            "const",
            "type",
            "struct",
            "interface",
            "if",
            "else",
            "for",
            "range",
            "return",
            "go",
            "chan",
            "select",
            "switch",
            "case",
            "break",
            "continue",
            "defer",
            "map",
            "true",
            "false",
            "nil",
        ],
        "java" => &[
            "public",
            "private",
            "protected",
            "class",
            "interface",
            "extends",
            "implements",
            "static",
            "final",
            "void",
            "new",
            "return",
            "if",
            "else",
            "for",
            "while",
            "do",
            "switch",
            "case",
            "break",
            "continue",
            "import",
            "package",
            "try",
            "catch",
            "finally",
            "throw",
            "throws",
            "this",
            "super",
            "true",
            "false",
            "null",
        ],
        "rb" => &[
            "def", "end", "class", "module", "if", "elsif", "else", "unless", "while", "until",
            "for", "do", "begin", "rescue", "ensure", "return", "yield", "require", "true",
            "false", "nil", "self",
        ],
        "sh" => &[
            "if", "then", "else", "elif", "fi", "for", "do", "done", "while", "case", "esac",
            "function", "return", "local", "export", "echo", "exit",
        ],
        "yaml" | "yml" => &["true", "false", "null", "yes", "no"],
        "html" | "htm" => &[
            "html", "head", "body", "div", "span", "script", "style", "title", "meta", "link",
            "href", "class", "id", "table", "tr", "td",
        ],
        "css" => &[
            "color",
            "background",
            "margin",
            "padding",
            "display",
            "position",
            "width",
            "height",
            "border",
            "flex",
            "grid",
        ],
        "xml" => &[
            "xml",
            "version",
            "encoding",
            "standalone",
            "DOCTYPE",
            "xmlns",
        ],
        "sql" => &[
            "select",
            "from",
            "where",
            "insert",
            "into",
            "values",
            "update",
            "set",
            "delete",
            "create",
            "table",
            "drop",
            "alter",
            "join",
            "inner",
            "left",
            "right",
            "outer",
            "on",
            "group",
            "by",
            "order",
            "having",
            "and",
            "or",
            "not",
            "null",
            "primary",
            "key",
            "foreign",
            "references",
        ],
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
        // Bytes, not `text[i..]`: `i` steps through multi-byte characters.
        if bytes[i..].starts_with(marker.as_bytes()) {
            let end = bytes[i..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(bytes.len(), |p| i + p);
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

/// Multi-line block comment between `start` and `end` markers (e.g. `/* */`
/// or `<!-- -->`). An unterminated block runs to end of text.
fn scan_block_comment(text: &str, start: &str, end: &str, out: &mut Vec<SyntaxSpan>) {
    let mut search_from = 0usize;
    while let Some(rel_start) = text[search_from..].find(start) {
        let abs_start = search_from + rel_start;
        let after_start = abs_start + start.len();
        let abs_end = text[after_start..]
            .find(end)
            .map(|p| after_start + p + end.len())
            .unwrap_or(text.len());
        out.push(SyntaxSpan {
            start: abs_start,
            end: abs_end,
            kind: SyntaxKind::Comment,
        });
        search_from = abs_end;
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

/// Best-effort numeric literal matcher: a run of digits and embedded `.`
/// separators (so `1.2.3` is tagged as one span) not touching an identifier
/// on either side, so `line5` and `foo123` are left to the identifier/keyword
/// layer rather than partially marked as numbers.
fn scan_numbers(text: &str, out: &mut Vec<SyntaxSpan>) {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() && (i == 0 || !is_ident_byte(bytes[i - 1])) {
            let start = i;
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                j += 1;
            }
            // A trailing identifier byte (e.g. `123abc`) means this was not
            // a clean numeric literal — leave it alone entirely.
            let end = j;
            if end < bytes.len() && is_ident_byte(bytes[end]) {
                i = end + 1;
                while i < bytes.len() && is_ident_byte(bytes[i]) {
                    i += 1;
                }
                continue;
            }
            let overlaps = out.iter().any(|s| {
                matches!(s.kind, SyntaxKind::Comment | SyntaxKind::String)
                    && start < s.end
                    && end > s.start
            });
            if !overlaps {
                out.push(SyntaxSpan {
                    start,
                    end,
                    kind: SyntaxKind::Number,
                });
            }
            i = end;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<TextLine> {
        text.split('\n')
            .enumerate()
            .map(|(i, l)| TextLine {
                line_index: i as u64,
                byte_offset: 0,
                text: l.to_owned(),
            })
            .collect()
    }

    fn has_kind(spans: &[SyntaxSpan], kind: SyntaxKind, text: &str, needle: &str) -> bool {
        spans
            .iter()
            .any(|s| s.kind == kind && &text[s.start..s.end] == needle)
    }

    #[test]
    fn unknown_extension_stays_plain() {
        let text = "whatever content 123 \"str\"";
        let spans = spans_for_window("xyz-nope", &lines(text));
        assert!(
            spans.is_empty(),
            "unknown extension must not produce spans, got {spans:?}"
        );
    }

    #[test]
    fn c_family_covers_keyword_comment_string() {
        for ext in ["c", "h"] {
            let text = "// leading comment\nint x = 1;\nchar *s = \"hi\";\n";
            let spans = spans_for_window(ext, &lines(text));
            assert!(
                has_kind(&spans, SyntaxKind::Keyword, text, "int"),
                "{ext} keyword"
            );
            assert!(
                has_kind(&spans, SyntaxKind::Comment, text, "// leading comment"),
                "{ext} comment"
            );
            assert!(
                has_kind(&spans, SyntaxKind::String, text, "\"hi\""),
                "{ext} string"
            );
        }
    }

    #[test]
    fn cpp_family_covers_keyword_comment_string() {
        for ext in ["cpp", "hpp"] {
            let text = "// note\nclass Foo { public: int x; };\nauto s = \"hi\";\n";
            let spans = spans_for_window(ext, &lines(text));
            assert!(
                has_kind(&spans, SyntaxKind::Keyword, text, "class"),
                "{ext} keyword"
            );
            assert!(
                has_kind(&spans, SyntaxKind::Comment, text, "// note"),
                "{ext} comment"
            );
            assert!(
                has_kind(&spans, SyntaxKind::String, text, "\"hi\""),
                "{ext} string"
            );
        }
    }

    #[test]
    fn go_covers_keyword_comment_string() {
        let text = "// pkg doc\nfunc main() {\n\ts := \"hi\"\n}\n";
        let spans = spans_for_window("go", &lines(text));
        assert!(has_kind(&spans, SyntaxKind::Keyword, text, "func"));
        assert!(has_kind(&spans, SyntaxKind::Comment, text, "// pkg doc"));
        assert!(has_kind(&spans, SyntaxKind::String, text, "\"hi\""));
    }

    #[test]
    fn java_covers_keyword_comment_string() {
        let text = "// header\npublic class Foo {\n\tString s = \"hi\";\n}\n";
        let spans = spans_for_window("java", &lines(text));
        assert!(has_kind(&spans, SyntaxKind::Keyword, text, "public"));
        assert!(has_kind(&spans, SyntaxKind::Comment, text, "// header"));
        assert!(has_kind(&spans, SyntaxKind::String, text, "\"hi\""));
    }

    #[test]
    fn ruby_covers_keyword_comment_string() {
        let text = "# note\ndef greet\n  s = \"hi\"\nend\n";
        let spans = spans_for_window("rb", &lines(text));
        assert!(has_kind(&spans, SyntaxKind::Keyword, text, "def"));
        assert!(has_kind(&spans, SyntaxKind::Comment, text, "# note"));
        assert!(has_kind(&spans, SyntaxKind::String, text, "\"hi\""));
    }

    #[test]
    fn shell_covers_keyword_comment_string() {
        let text = "# note\nif [ -f x ]; then\n  echo \"hi\"\nfi\n";
        let spans = spans_for_window("sh", &lines(text));
        assert!(has_kind(&spans, SyntaxKind::Keyword, text, "if"));
        assert!(has_kind(&spans, SyntaxKind::Comment, text, "# note"));
        assert!(has_kind(&spans, SyntaxKind::String, text, "\"hi\""));
    }

    #[test]
    fn yaml_family_covers_keyword_comment_string() {
        for ext in ["yaml", "yml"] {
            let text = "# note\nkey: \"hi\"\nflag: true\n";
            let spans = spans_for_window(ext, &lines(text));
            assert!(
                has_kind(&spans, SyntaxKind::Keyword, text, "true"),
                "{ext} keyword"
            );
            assert!(
                has_kind(&spans, SyntaxKind::Comment, text, "# note"),
                "{ext} comment"
            );
            assert!(
                has_kind(&spans, SyntaxKind::String, text, "\"hi\""),
                "{ext} string"
            );
        }
    }

    #[test]
    fn html_family_covers_keyword_comment_string() {
        for ext in ["html", "htm"] {
            let text = "<!-- note -->\n<div class=\"hi\">text</div>\n";
            let spans = spans_for_window(ext, &lines(text));
            assert!(
                has_kind(&spans, SyntaxKind::Keyword, text, "div"),
                "{ext} keyword"
            );
            assert!(
                has_kind(&spans, SyntaxKind::Comment, text, "<!-- note -->"),
                "{ext} comment"
            );
            assert!(
                has_kind(&spans, SyntaxKind::String, text, "\"hi\""),
                "{ext} string"
            );
        }
    }

    #[test]
    fn css_covers_keyword_comment_string() {
        let text = "/* note */\n.box { color: red; background: url(\"hi\"); }\n";
        let spans = spans_for_window("css", &lines(text));
        assert!(has_kind(&spans, SyntaxKind::Keyword, text, "color"));
        assert!(has_kind(&spans, SyntaxKind::Comment, text, "/* note */"));
        assert!(has_kind(&spans, SyntaxKind::String, text, "\"hi\""));
    }

    #[test]
    fn xml_covers_keyword_comment_string() {
        let text = "<!-- note -->\n<xml version=\"1.0\">\n";
        let spans = spans_for_window("xml", &lines(text));
        assert!(has_kind(&spans, SyntaxKind::Keyword, text, "xml"));
        assert!(
            has_kind(&spans, SyntaxKind::Comment, text, "<!-- note -->"),
            "xml comment"
        );
        assert!(has_kind(&spans, SyntaxKind::String, text, "\"1.0\""));
    }

    #[test]
    fn sql_covers_keyword_comment_string() {
        let text = "-- note\nselect * from t where name = \"hi\";\n";
        let spans = spans_for_window("sql", &lines(text));
        assert!(has_kind(&spans, SyntaxKind::Keyword, text, "from"));
        assert!(has_kind(&spans, SyntaxKind::Comment, text, "-- note"));
        assert!(has_kind(&spans, SyntaxKind::String, text, "\"hi\""));
    }

    #[test]
    fn numeric_literals_are_tagged_across_languages() {
        for (ext, text) in [
            ("rs", "let x = 42;\nlet y = 3.14;\n"),
            ("c", "int x = 42;\ndouble y = 3.14;\n"),
            ("go", "x := 42\n"),
            ("sql", "SELECT 42 FROM t;\n"),
        ] {
            let spans = spans_for_window(ext, &lines(text));
            assert!(
                has_kind(&spans, SyntaxKind::Number, text, "42"),
                "{ext}: expected a Number span for `42`, got {spans:?}"
            );
        }
        let decimal_text = "let y = 3.14;\n";
        let decimal_spans = spans_for_window("rs", &lines(decimal_text));
        assert!(
            has_kind(&decimal_spans, SyntaxKind::Number, decimal_text, "3.14"),
            "expected a Number span covering the whole decimal literal, got {decimal_spans:?}"
        );
    }

    #[test]
    fn numbers_do_not_swallow_identifiers_containing_digits() {
        let text = "let line5 = 1;\n";
        let spans = spans_for_window("rs", &lines(text));
        assert!(
            !has_kind(&spans, SyntaxKind::Number, text, "5"),
            "digit inside an identifier must not become its own Number span, got {spans:?}"
        );
        assert!(
            has_kind(&spans, SyntaxKind::Number, text, "1"),
            "the real numeric literal must still be tagged, got {spans:?}"
        );
    }

    /// Regression: Quick View hung on "Loading…" for a `.ts` file whose doc
    /// comment held `§` — the line-comment scan sliced the text inside that
    /// two-byte character and panicked.
    #[test]
    fn line_comment_scan_survives_multibyte_text() {
        let text = "/**\n * § add — x\n */\nconst a = 1; // naïve ✓\n";
        for ext in ["ts", "py", "sql"] {
            spans_for_window(ext, &lines(text));
        }
        let spans = spans_for_window("ts", &lines(text));
        assert!(has_kind(&spans, SyntaxKind::Comment, text, "// naïve ✓"));
    }

    #[test]
    fn numbers_inside_strings_and_comments_are_not_double_tagged() {
        let text = "// 2024\nlet s = \"2024\";\n";
        let spans = spans_for_window("rs", &lines(text));
        assert!(
            !spans.iter().any(|s| s.kind == SyntaxKind::Number
                && s.start >= text.find("// 2024").unwrap()
                && s.end <= text.find("// 2024").unwrap() + "// 2024".len()),
            "a numeric run inside a comment must not also get a Number span, got {spans:?}"
        );
        assert!(
            !spans.iter().any(|s| s.kind == SyntaxKind::Number
                && text.get(s.start..s.end) == Some("2024")
                && s.start > text.find("s = ").unwrap()),
            "a numeric run inside a string must not also get a Number span, got {spans:?}"
        );
    }
}
