## ADDED Requirements

### Requirement: Viewer text search supports bounded regular expressions
`ViewerSession` text search SHALL accept `regex: bool` (default `false`) and `case_sensitive: bool`. When `regex = true`, Helm SHALL compile the pattern with linear-time bounds (refusing invalid or over-limit patterns with a typed error before scanning), stream matches across chunks with cancellation support, and return match highlight ranges for the active text window.

#### Scenario: Regex search finds matching lines and rejects invalid syntax
- **WHEN** viewer search runs with `regex = true` and pattern `ERR-[0-9]{3}` over a text file
- **THEN** match navigation lands on each matching token and reports its line/column range
- **AND WHEN** viewer search runs with `regex = true` and pattern `[unclosed`
- **THEN** search fails with a typed invalid-regex error without modifying viewer position

### Requirement: Viewer provides safe bounded Markdown, CSV/TSV table, and PDF page previews
When viewing a readable file whose detected `DocumentKind` is Markdown, CSV/TSV, or PDF, `ViewerSession` SHALL expose a rich presentation alongside raw `Text` and `Hex` modes:
- **Markdown:** parsed into typed safe blocks up to a bounded byte cap with raw HTML/scripts stripped and no remote network fetches; oversized Markdown files fall back to streaming `Text` with a notice.
- **CSV/TSV:** streamed as bounded row/column windows with delimiter detection and no full-file load on large files.
- **PDF:** loaded one bounded page at a time with page count, page navigation (`next`/`prev`/`goto_page`), strict memory caps, and graceful fallback to document metadata on encrypted, corrupt, or unsupported files without panicking.

#### Scenario: Large CSV opens as a bounded table window
- **WHEN** `view.open` opens a multi-megabyte `.csv` file in table preview
- **THEN** only the requested row window is parsed and returned with detected columns, without loading the entire file into memory

#### Scenario: Markdown strips unsafe raw HTML
- **WHEN** `view.open` renders a `.md` file containing `<script>alert(1)</script>` and `# Heading`
- **THEN** the typed block output includes `Heading` and excludes executable script markup

#### Scenario: Corrupt PDF falls back without crashing
- **WHEN** `view.open` targets a truncated or encrypted `.pdf` fixture
- **THEN** Helm reports a typed fallback notice and remains responsive with raw/hex inspection still available
