## Context

See `proposal.md` for motivation. Today `ViewerSession` ([crates/helm-core/src/viewer/session.rs](../../../../crates/helm-core/src/viewer/session.rs)) stores only `extension` from `rsplit_once('.')`, passes it to a 16-extension keyword scanner in [syntax.rs](../../../../crates/helm-core/src/viewer/syntax.rs) emitting 4 span kinds (`Keyword`, `Comment`, `String`, `Number`), and exposes rich previews (`Markdown`, `Table`, `Pdf`) via `Query::ViewerDocumentPreview` and `Query::ViewerTableWindow` ([viewer_preview.rs](../../../../crates/helm-api/src/viewer_preview.rs)). Both `helm-desktop` ([richPreview.ts](../../../../apps/helm-desktop/frontend/src/overlays/richPreview.ts)) and `helm-tui` ([viewer_document.rs](../../../../apps/helm-tui/src/viewer_document.rs)) currently guess which files have rich previews from path regexes/extensions, and `helm-tui` styles search matches (`match_spans`) but not syntax `spans`.

Two in-flight changes also touch `internal-viewer`:
- `jsonl-viewer-and-link-targets` owns interactive record-by-record `.jsonl` viewing.
- `viewer-log-follow` owns live log tailing and regex line filtering.

This design stays strictly additive and disjoint from both.

## Goals / Non-Goals

**Goals:**
- Resolve developer file types accurately from exact filenames, compound patterns (`.env.*`, `*.env`, `env.*.example`, `Dockerfile.*`), curated extensions (~50+ types), and first-line shebangs without extra VFS reads.
- Keep text syntax highlighting strictly `O(visible window)` in `helm-core` with zero new third-party dependencies and no panicking code paths.
- Deliver bounded, data-only structured previews for key-value configs (`.env*`, `.ini`/`.cfg`/`.conf`/`.properties`/`.editorconfig`) and pretty-printed syntax-highlighted previews for JSON/JSONC and XML, reusing workspace `serde_json` and `quick-xml`.
- Make `helm-core` the single source of truth for which files offer a formatted preview so Desktop, TUI, and CLI never drift on compound filenames.
- Style all 7 syntax span kinds in both Desktop (all 4 themes) and TUI (semantic terminal roles with search-match precedence).

**Non-Goals:**
- Adding `syntect`, `tree-sitter`, or any grammar bundle dependency.
- Full-file AST parsing or cross-window multi-line lexer state.
- Reformatting source code files in `Preview` mode (source code keeps 1:1 line numbers).
- Record-by-record `.jsonl` navigation (owned by `jsonl-viewer-and-link-targets`) or live log follow/filtering (owned by `viewer-log-follow`).
- Secret detection or value masking in `.env` previews.

## Decisions

### 1. Keep a zero-dependency window-local lexer in `helm-core` instead of `syntect` or `tree-sitter`
- **Choice:** Replace the flat `keywords_for_ext` switch in `syntax.rs` with a structured, data-driven language table (`LanguageId` + per-family lexing rules) operating strictly on the returned `TextWindow`.
- **Rationale:** Helm's viewer contract (P1) guarantees bounded reads and instant jumps to arbitrary offsets in multi-gigabyte files, and Quick View switches files rapidly during arrow-key browsing. Both `syntect` and `tree-sitter` require prefix scanning from line 1 to maintain state at line *N*, add substantial binary/build weight, and default `syntect` grammars omit `.env`, TOML, TypeScript/TSX, Dockerfile, HCL, PowerShell, and `.log` anyway. A pure-Rust single-pass window lexer handles every target format in microseconds with zero backtracking or C FFI.
- **Alternatives considered:**
  - `syntect` with custom grammar pack (`two-face`): better multi-line accuracy for complex code, rejected due to prefix-scan cost, `fancy-regex`/`onig` backtracking or C dep, and binary size.
  - `tree-sitter`: rejected due to per-language C grammar crates and full-file AST requirement.

### 2. File-type resolution hierarchy (filename -> compound -> extension -> shebang)
- **Choice:** Introduce `FileSyntax::detect(filename: &str, leading_line: Option<&str>) -> Option<LanguageId>` computed once during `ViewerSession::open` (using the leading bytes already sniffed by `detect_bom_and_encoding` / `resolve_mode`, incurring zero extra VFS reads).
- **Resolution order:**
  1. Exact case-insensitive basenames: `.env`, `dockerfile`, `makefile`, `gnumakefile`, `justfile`, `procfile`, `cmakelists.txt`, `cargo.lock` (TOML), `.gitignore`, `.dockerignore`, `.editorconfig`, `.npmrc`, `.prettierrc`, `.eslintrc`, `codeowners`.
  2. Compound/prefix basenames: `.env.*`, `*.env`, `env.*` ending in `.example`/`.sample`/`.template`/`.local`/`.development`/`.production`/`.staging`/`.test` (matching real-world files like `env.production.example`), `dockerfile.*`, `*.dockerfile`, `*.mk`.
  3. Extension table covering the documented ~50+ config, data, web/UI, systems/backend, shell/ops, diff, and log extensions.
  4. Optional first-line `#!` shebang sniff when steps 1–3 return `None` (`sh`/`bash`/`zsh`/`fish`, `python`/`python3`, `node`/`deno`/`bun`, `ruby`, `perl`, `php`, `pwsh`).

### 3. Additive semantic `SyntaxKind` set (`key`, `type`, `operator`)
- **Choice:** Extend `SyntaxKind` / `ViewSyntaxKind` with `Key`, `Type`, and `Operator` alongside `Keyword`, `Comment`, `String`, and `Number`.
- **Scanning rules:**
  - Single-pass character/line scanner (eliminating multi-pass overlap bugs) with precedence: comments/strings first, then format-specific constructs, then numbers/keywords.
  - Double-quoted, single-quoted (where valid — e.g. JS/TS/Py/Shell/SQL/YAML/TOML/CSS/HTML/`.env`, not Rust char/lifetime ambiguity), and backtick template strings (JS/TS/Go/Shell).
  - Context-aware `#` comments: in `.env`/INI/properties/shell/YAML, `#` starts a comment only at line start or after whitespace outside quotes, so `mongodb://...#frag` and CSS/config `#fff` are never mis-tagged.
  - Dedicated line-aware families:
    - **Dotenv / INI / Properties:** `[section]` -> `Type`; key before `=` / `:` (including optional leading `export ` keyword in `.env`) -> `Key`; `=` / `:` -> `Operator`; boolean keywords (`true`/`false`/`yes`/`no`/`null`), numbers, quoted strings.
    - **JSON / YAML / TOML:** object/mapping keys -> `Key`; `[table]` / `[[array]]` headers -> `Type`; `:` / `=` -> `Operator`; strings, numbers, booleans/null.
    - **Diff / Patch:** `@@ ... @@` -> `Type`; `+++` / `---` headers -> `Keyword`; leading `+` / `-` markers -> `Operator` (or line prefix).
    - **Logs (`.log`):** ISO/common timestamps -> `Comment` or `Number`; `ERROR`/`FATAL`/`CRIT` -> `Operator`, `WARN`/`WARNING` -> `Type`, `INFO` -> `Keyword`, `DEBUG`/`TRACE` -> `Comment`; `key=value` pairs -> `Key`/`Operator`.
    - **Markup (HTML/XML/SVG/Vue/Svelte):** tag names -> `Type`, attribute names -> `Key`, `=` -> `Operator`, strings, `<!-- -->` comments.

### 4. Core-owned `rich_preview` advertisement and bounded data-only preview types
- **Choice:**
  - Keep `ViewResult.document_kind` strictly unchanged for system documents (`pdf`, `word`, `excel`, `powerpoint`, `opendocument`, `epub`) so the document info-card contract in `desktop-viewer` is unaffected.
  - Add `#[serde(default, skip_serializing_if = "Option::is_none")] pub rich_preview: Option<ViewerDocumentKind>` to `ViewResult` (`helm-api`), populated by `ViewerSession` for `Markdown`, `Pdf`, `KeyValue`, and `FormattedText`. (CSV/TSV continues using `Query::ViewerTableWindow`.)
  - Extend `ViewerDocumentKind` with `KeyValue` and `FormattedText`, `ViewerDocumentPreview` with `KeyValue(DocumentPreview<KeyValuePreview>)` and `FormattedText(DocumentPreview<FormattedTextPreview>)`, and `PreviewFallback` with typed `KeyValue*` and `Formatted*` fallback variants.
- **Bounds and safety (matching `markdown.rs` pattern via `session.read_text_prefix(cap + 1)`):**
  - **Key-value preview (`key_value.rs`):** `MAX_KEY_VALUE_BYTES = 1 MiB`, `MAX_KEY_VALUE_ITEMS = 4_096`. Preserves comment lines/blocks and `[section]` headers in source order, keeps values unmasked, and tags lightweight `KeyValueKind` (`Empty`, `Boolean`, `Number`, `Url`, `Quoted`, `Plain`).
  - **Formatted text preview (`formatted.rs`):** `MAX_FORMATTED_BYTES = 1 MiB`, `MAX_FORMATTED_LINES = 8_192`, `MAX_FORMATTED_DEPTH = 64`.
    - **JSON:** validated and pretty-printed via workspace `serde_json` (2-space indent) with depth tracking, then syntax-highlighted via `syntax::spans_for_window`.
    - **JSONC (and `.json` containing comments, e.g. `tsconfig.json`):** validated after bounded comment/trailing-comma stripping; formatted via a bounded comment-preserving JSONC formatter so comments are not silently discarded, or falls back to `FormattedInvalidSyntax` if malformed.
    - **XML:** parsed and re-indented via workspace `quick-xml` (no DTD/external entity expansion, matching `docs/tech-stack.md`), rejecting malformed/over-deep XML with typed fallback reasons, then syntax-highlighted via `syntax::spans_for_window`.
  - Any cap breach, invalid UTF-8, or parse error returns `DocumentPreview::RawText(reason)` with zero panics; frontends show a quiet notice and fall back to streaming highlighted `Text`.

### 5. Frontend and CLI rendering
- **Desktop (`helm-desktop`):**
  - Add `--syntax-key`, `--syntax-type`, and `--syntax-operator` tokens across all 4 theme blocks in `styles/tokens.css`, plus `.file-preview__seg--key`, `--type`, `--operator` in `styles/base.css` and `filePreview.ts`/`FilePreview.tsx`.
  - Update `richPreview.ts` to read `ViewResult.rich_preview` (keeping CSV/TSV table fallback) and add `KeyValuePreview` (grouped sections/comments + aligned key/value rows with value-kind styling) and `FormattedTextPreview` (rendered syntax-highlighted lines with line numbers) in `DocumentPreview.tsx`.
  - Cursor movement in Quick View cancels in-flight `ViewerDocumentPreview` requests via the existing `cancelled` effect cleanup and generation guard.
- **TUI (`helm-tui`):**
  - Map `ViewSyntaxKind` to terminal-safe `TuiTheme` roles in `theme.rs` and apply them in `viewer.rs` while keeping `match_spans` higher priority than syntax spans and preserving grapheme/cell-width horizontal clipping.
  - Extend `viewer_document.rs` to consult `ViewResult.rich_preview` and render `KeyValue` and `FormattedText` previews into styled `Vec<Line<'static>>` with `RawText` fallback notice.
- **CLI (`helm-cli`):**
  - Extend `CliViewMode` / viewer preview queries so `helm-cli view` can request `key-value` and `formatted-text` previews (and inspect syntax spans in JSON/text output), backed by end-to-end tests in `tests/viewer_previews.rs`.

## Risks / Trade-offs

- **Window-local lexer cannot track multi-line comments/strings starting above the viewport** -> Acceptable trade-off for guaranteed `O(window)` performance on multi-GB files; single-line comments, strings, keys, numbers, and keywords remain accurate at any offset.
- **Additive `ViewSyntaxKind` / `ViewerDocumentKind` / `ViewResult.rich_preview` changes wire schemas** -> Update `helm-api` snapshots, regenerate desktop TypeScript types (`generate:api`), and update exhaustive matches in `helm-core`, `helm-cli`, `helm-tui`, and `helm-desktop` in the same change.
- **TUI syntax colors on 16-color / `NO_COLOR` terminals** -> Reuse `TuiTheme` semantic roles (including system-theme named colors and `NO_COLOR`-safe fallbacks) so readability never degrades on limited terminals.
- **XML pretty-printing mixed-content text nodes** -> Preserve whitespace inside text-only elements (`<tag>text</tag>` stays single-line) and indent only element-only containers so output stays readable without altering semantics.
