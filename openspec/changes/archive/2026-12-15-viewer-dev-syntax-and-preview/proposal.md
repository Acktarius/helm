## Why

Helm is a developer-focused file manager, yet Quick View (`Ctrl+Q`) and the internal viewer (`F3`) render everyday developer files such as `.env`, `.env.example`, `Dockerfile`, `Makefile`, `.tsx`, `.ps1`, `.diff`, and `.log` as plain unhighlighted text, and offer no formatted preview for config or minified JSON/XML files. Highlighting only 16 last-dot extensions with 4 token kinds leaves too many real project files hard to scan.

## What Changes

- **Filename, compound-extension, and shebang detection in `helm-core`**: replace last-dot-only extension lookup (`rsplit_once('.')`) with a core file-type resolver that matches exact filenames (`Dockerfile`, `Makefile`, `Justfile`, `CMakeLists.txt`, `Cargo.lock`, `.gitignore`, `.editorconfig`, `CODEOWNERS`), prefix/compound patterns (`.env`, `.env.*`, `*.env`, `Dockerfile.*`), an expanded curated set of ~50+ developer text extensions (config, web/UI, backend/systems, shell/ops, diffs, logs), and first-line shebangs for extensionless scripts.
- **Upgraded built-in window-local syntax lexer**: keep zero-dependency, `O(visible window)` highlighting in `helm-core` (no `syntect` or `tree-sitter`) so Quick View and deep jumps into huge files stay instant. Add additive semantic token kinds (`key`, `type`, `operator`) alongside `keyword`, `comment`, `string`, and `number`; support single-quoted and backtick strings, context-aware `#` comments (not inside URLs or hex colors), and line-aware rules for `.env`, `.ini`/`.properties`, `.diff`/`.patch`, and `.log`.
- **Bounded formatted previews in `Preview` (`Auto` mode) for data and config files**:
  - **Key-value configs (`.env`, `.env.*`, `*.env`, `.ini`, `.cfg`, `.conf`, `.properties`, `.editorconfig`)**: render a clean structured key/value/section preview grouped by `#` comment blocks or `[section]` headers, with typed value spans and values shown unmasked by default.
  - **JSON / JSONC and XML**: bounded pretty-printed, syntax-highlighted preview (reusing existing `serde_json` and `quick-xml`, no new crates) so minified `package-lock.json`, API payloads, or single-line XML are immediately readable.
  - Files exceeding the preview byte/node cap, invalid UTF-8, or malformed inputs fall back cleanly to syntax-highlighted raw `Text` with a typed fallback notice; `Text` mode always remains raw line-for-line source.
  - Source code files (`.rs`, `.ts`, `.py`, `Dockerfile`, `.sh`, `.sql`, etc.) are **not** reformatted in `Preview`; they keep 1:1 line numbers with upgraded syntax highlighting.
- **Cross-frontend and CLI support**:
  - `helm-api` exposes additive `ViewSyntaxKind`, `ViewerDocumentKind`, `ViewerDocumentPreview`, and `PreviewFallback` variants (with schema snapshot and desktop TypeScript binding updates).
  - `helm-desktop` adds theme tokens for the new syntax kinds across all themes and renders the structured key-value and pretty-printed JSON/XML previews in the shared F3 / Quick View surface.
  - `helm-tui` styles text windows using core syntax spans and renders the new formatted previews in terminal-portable form.
  - `helm-cli` exposes the new formatted previews and verifies highlighting and formatted previews end-to-end.
- **Non-goals**:
  - No `syntect` / `tree-sitter` dependency or full-file AST parsing.
  - No JSON Lines (`.jsonl` / `.ndjson`) record-by-record formatted preview (`.jsonl` receives syntax highlighting here; interactive record stepping is owned by the separate `jsonl-viewer-and-link-targets` change).
  - No automatic secret redaction/masking in `.env` previews (may be considered as an opt-in toggle later).
  - No live log tailing or filtering (owned by `viewer-log-follow`).

## Capabilities

### New Capabilities

<!-- None: this change extends existing viewer, quick-view, API, desktop, and TUI capabilities. -->

### Modified Capabilities

- `internal-viewer`: filename/compound/shebang file-type detection, expanded ~50+ developer text language set, additive `key`/`type`/`operator` syntax span kinds, and bounded structured key-value and pretty-printed JSON/XML previews alongside raw `Text` and `Hex`.
- `quick-view`: Quick View supports the new structured key-value and pretty-printed JSON/XML previews with the same immediate cursor cancellation as Markdown/CSV/PDF.
- `frontend-api`: additive `ViewSyntaxKind` variants (`key`, `type`, `operator`), additive `ViewerDocumentKind` / `ViewerDocumentPreview` / `PreviewFallback` variants for structured key-value and formatted text previews, guarded by the API schema snapshot.
- `desktop-viewer`: render the new syntax token kinds with theme tokens in all desktop themes and render structured key-value and pretty-printed JSON/XML previews in the shared F3 / Quick View reader with one-key switching to raw `Text` or `Hex`.
- `helm-tui`: render core syntax spans and the new structured key-value and formatted JSON/XML previews in TUI F3 viewer and Quick View using semantic terminal theme roles.

## Impact

- **`crates/helm-core`**: `src/viewer/syntax.rs`, `src/viewer/session.rs`, new `src/viewer/key_value.rs` and `src/viewer/formatted.rs` (JSON/JSONC + XML bounded formatters reusing `serde_json` and `quick-xml`), `src/viewer/mod.rs`, `src/workspace/mod.rs`. No new third-party crates.
- **`crates/helm-api`**: `src/lib.rs`, `src/viewer_preview.rs`, API schema snapshots, and regenerated desktop TypeScript types.
- **`apps/helm-desktop`**: `frontend/src/overlays/filePreview.ts`, `FilePreview.tsx`, `richPreview.ts`, `DocumentPreview.tsx`, `styles/tokens.css`, `styles/base.css`, plus unit/DOM tests.
- **`apps/helm-tui`**: `src/viewer.rs`, `src/viewer_document.rs`, `src/theme.rs`, plus TUI viewer tests.
- **`apps/helm-cli`**: `src/lib.rs` viewer preview subcommand/mode flags and `tests/viewer_previews.rs` e2e coverage.
- **Docs**: `docs/user-guide.md` and `docs/running-helm.md` viewer/Quick View sections.

## Decision record

This change is recorded as ADR-0202 (`docs/adr/0202-window-local-dev-syntax-and-bounded-formatted-previews.md`).
