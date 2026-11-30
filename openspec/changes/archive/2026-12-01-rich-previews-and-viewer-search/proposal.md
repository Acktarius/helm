## Why

Total Commander's Lister (`F3` / `Ctrl+Q` Quick View) with common plugins gives users regex text search plus readable previews for Markdown docs, CSV/TSV tables, and PDF pages without launching heavy external applications. Helm's internal viewer already streams text, hex, syntax-highlighted code, and images (`ADR-0042` / `ADR-0080` / `ADR-0082`), but search is literal-only and document files only show raw text or metadata cards (`docs/roadmap.md` R3).

## What Changes

- **Regex search in `internal-viewer`:** extend the existing bounded, cancellable viewer search (`ADR-0080`) with an explicit `regex: bool` flag (using the `regex` crate already accepted by `ADR-0073`) and `case_sensitive: bool`, enforcing strict pattern compile/size limits and returning match highlight spans on visible text windows.
- **Rendered Markdown preview (`Markdown` view presentation):** parse bounded Markdown files in core into a safe, sanitized structured AST/block model (no raw script execution or remote image fetching!) so desktop renders clean themed prose/tables/code blocks and TUI renders styled readable blocks, with instant toggle back to raw `Text` / `Hex`.
- **Windowed CSV / TSV table preview (`Table` view presentation):** sniff delimiter (`,`, `\t`, `;`) and header row from bounded byte windows without loading full multi-GB CSV files, exposing row/column windows (`Query::ViewerTableWindow`) with column alignment and horizontal scroll in desktop, TUI, and CLI.
- **Bounded PDF page preview (`Pdf` view presentation):** render one bounded page per request with strict page-size, memory, and timeout caps. Desktop F3 and Quick View scroll through a bounded window with page navigation. Corrupt, encrypted, or unsupported PDFs fall back to the existing document summary card.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `internal-viewer`: add bounded regex search, sanitized Markdown block preview, windowed CSV/TSV table preview, and bounded page-at-a-time PDF preview over any readable VFS path.
- `quick-view`: allow `Ctrl+Q` Quick View to use the same bounded Markdown/CSV/PDF previews and raw-text toggle without blocking cursor movement.
- `desktop-viewer`: render regex toggle, Markdown prose view, virtualized CSV table view, and PDF page canvas with page navigation and strict XSS/remote-load isolation.
- `frontend-api`: additive `regex` viewer search flag, `ViewerDocumentPreview` / `TableWindow` / `PdfPageSnapshot` query results, guarded by the schema snapshot.

## Impact

- `crates/helm-core`: regex search in `ViewerSession`, bounded Markdown parser (`pulldown-cmark` evaluated against `docs/tech-stack.md`), streaming CSV/TSV window reader, bounded PDF adapter (evaluate pure-Rust/platform renderer and record ADR on dependency choice before implementation), updated snapshots.
- `crates/helm-api`: additive viewer search & rich-preview response types; schema snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: CLI `view --regex` / `--mode table|markdown|pdf`, Desktop viewer & Quick View renderers, TUI Markdown/table views.
- Docs: update `docs/user-guide.md` and `docs/roadmap.md` (R3).

## Decision record

[ADR-0152](../../../../docs/adr/0152-isolate-bounded-pdf-page-rendering.md) records the PDF renderer choice and the limits enforced by its worker process.
