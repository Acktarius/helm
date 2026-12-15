# 0202. Window-local developer syntax highlighting and core-advertised bounded formatted previews

- **Status**: Accepted
- **Date**: 2026-12-15
- **Area**: `helm-core`, `helm-api`, `helm-desktop`, `helm-tui`, `helm-cli`
- **Related**: `openspec/changes/archive/2026-12-15-viewer-dev-syntax-and-preview/`

## Context

Helm's internal viewer (`F3`) and Quick View (`Ctrl+Q`) previously mapped only 16 last-dot extensions to 4 syntax token kinds and offered no structured or formatted previews for developer config and data files (`.env`, `.env.*`, `.ini`, `.properties`, minified JSON/JSONC, or XML). Heavy full-file highlighters (`syntect`, `tree-sitter`) would add binary/startup weight and violate Helm's `O(visible window)` viewer guarantee (P1), while duplicating filename detection across desktop, TUI, and CLI frontends would cause drift (P2).

## Decision

1. **Zero-dependency, window-local lexer in `helm-core`.** Replace last-dot extension lookup with `FileSyntax::detect(filename, leading_line)` matching exact basenames (`Dockerfile`, `Makefile`, `GNUmakefile`, `Justfile`, `CMakeLists.txt`, `Cargo.lock`, `.gitignore`, `.dockerignore`, `.editorconfig`, `.npmrc`, `CODEOWNERS`), compound patterns (`.env`, `.env.*`, `*.env`, `env.<variant>.<suffix>`, `Dockerfile.*`, `*.dockerfile`, `*.mk`, `tsconfig*.json`), ~50+ developer extensions, and leading `#!` shebangs reusing the existing encoding sample (zero extra VFS reads). Emit 7 semantic `ViewSyntaxKind` variants (`keyword`, `comment`, `string`, `number`, `key`, `type`, `operator`) strictly over the visible text window with CSS-scoped URL guards and UTF-8 boundary safety.
2. **Core-advertised `ViewResult.rich_preview`.** `helm-core` advertises structured preview availability via an additive, optional `ViewResult.rich_preview: Option<ViewerDocumentKind>` field while leaving `ViewResult.document_kind` untouched for system-document info cards. Frontends consult `rich_preview` instead of duplicating extension/compound-name rules.
3. **Bounded formatted previews with typed `RawText` fallback.**
   - **Key-value configs (`key-value`):** `.env*`, `.ini`/`.cfg`/`.conf`, `.properties`, and `.editorconfig` parse via bounded prefix reads (`1 MiB` / `4,096` items) into ordered sections, comments, and unmasked key/value entries with value-kind tags.
   - **Formatted JSON / JSONC / XML (`formatted-text`):** `.json`, `.jsonc`, `.json5`, `tsconfig*.json`, and `.xml` format via existing `serde_json` and DTD/entity-safe `quick-xml` (no external entity expansion; `1 MiB` / `8,192` lines / depth `64`), splitting all `\r\n`/`\n`/`\r` line breaks before attaching window-local syntax spans. `.jsonl`, `.ndjson`, `.svg`, and `.plist` stay raw highlighted text; source code is never reformatted.
   - Oversized, invalid UTF-8, or malformed inputs return typed `PreviewFallback` reasons and fall back to highlighted raw `Text`.

## Alternatives considered

- **`syntect` or `tree-sitter`** — rejected: adds large grammar bundles/binary weight and encourages full-file parsing rather than strictly window-local scanning on huge files and rapid Quick View scrubbing.
- **Frontend-only filename detection and formatting** — rejected: duplicates parsing logic across desktop, TUI, and `helm-cli`, breaking P2 (headless backend proof).
- **Automatic `.env` secret redaction** — rejected as default: developers open `.env` in a local file manager to inspect values; opt-in masking can be added later without changing the core preview contract.

## Consequences

### Positive
- Everyday developer files (`.env*`, `Dockerfile`, `Makefile`, `.log`, `.diff`, JSON/JSONC/XML, scripts with `#!`) highlight and preview consistently across `helm-desktop`, `helm-tui`, and `helm-cli` with zero new crates.
- Memory and CPU stay strictly bounded by visible window size or explicit 1 MiB preview caps.

### Negative
- Window-local scanning cannot track multiline block comments or template literals that start above the visible window.
- Files above 1 MiB or depth 64 fall back to raw highlighted text rather than streaming partial formatted trees.

### Neutral
- `helm-api` additions (`ViewSyntaxKind`, `ViewResult.rich_preview`, `ViewerDocumentKind`, `ViewerDocumentPreview`, `PreviewFallback`) are strictly additive; existing consumers ignoring `rich_preview` continue to work unchanged.

## References

- Archive: `openspec/changes/archive/2026-12-15-viewer-dev-syntax-and-preview/`
- Specs: `openspec/specs/internal-viewer/spec.md`, `openspec/specs/quick-view/spec.md`, `openspec/specs/frontend-api/spec.md`, `openspec/specs/desktop-viewer/spec.md`, `openspec/specs/helm-tui/spec.md`
- Docs: `docs/user-guide.md` § Find, view, and rename; `docs/running-helm.md` § Internal viewer
