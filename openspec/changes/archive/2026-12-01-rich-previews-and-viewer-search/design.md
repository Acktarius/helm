## Context

See `proposal.md` — Why and `docs/roadmap.md` R3. Helm's `ViewerSession` streams over any `VfsProvider` without loading full files (ADR-0042), owns bounded cancellable search state (ADR-0080), and reports detected `DocumentKind` as answer fields rather than forcing mode lock-in (ADR-0082).

## Goals / Non-Goals

**Goals:**
- Treat every previewed Markdown, CSV, and PDF file as **untrusted input** — zero panics, zero XSS/script execution, zero network fetches, and strict memory/byte/time caps.
- Keep `Ctrl+Q` Quick View instant when arrowing down a directory (cancel stale previews immediately on cursor move).
- Preserve one-keystroke fallback to raw `Text` and `Hex` modes for every document.

**Non-Goals:**
- Office suite rendering (`.docx`/`.xlsx`/`.pptx`) or video/audio playback in this change.
- Editing Markdown, CSV, or PDF inside the viewer (F3 remains strictly read-only).
- Full-text search across rendered PDF graphics (viewer search operates on text/CSV/Markdown streams; PDF page text search is a follow-up if needed).

## Decisions

1. **Regex search reuses `regex` crate with explicit DFA/size limits and single-line streaming.**
   - *Rationale:* Each `regex` match takes linear time in the input for a fixed pattern. The line limit bounds the input when enumerating matches. Invalid patterns fail validation before a worker starts. Searches stay chunked and cancellable per ADR-0080.
   - *Limits:* Patterns are limited to 4 KiB and the compiled pattern and DFA cache each have a 256 KiB limit. A physical line can span multiple reads. Regex search skips lines over 128 KiB and continues from the next line. Navigation uses non-overlapping matches with non-empty byte ranges. Literal search retains its existing comparison and overlap behavior.

2. **Markdown renders from a structured, sanitized core representation — never raw untrusted HTML.**
   - *Rationale:* Core parses Markdown (up to a bounded size cap, e.g., 4 MiB; larger `.md` files fall back to streaming `Text` with an informational banner) into typed safe blocks (headings, paragraphs, lists, fenced code, tables, links) stripping raw HTML/scripts and disallowing automatic remote URL fetches. Both desktop and TUI consume the same typed block model (P2).
   - *Dependency choice:* `pulldown-cmark` provides CommonMark events and table support in pure Rust under MIT. The default HTML output features are disabled. Helm converts events directly to typed data, keeps only HTTP(S) link targets for explicit actions, and keeps image alt text. The parser has a 4 MiB input cap, 32,768-event cap, and a 48-frame nesting limit. The text viewer remains available on fallback.

3. **CSV / TSV table view streams row windows from bounded file offsets.**
   - *Rationale:* A 500 MiB `.csv` log must open instantly just like a 500 MiB `.txt` file. Core indexes line/record offsets incrementally up to the requested window (handling quoted multi-line fields up to a bounded record byte cap), sniffs delimiter from the first 16 KiB, and returns only the visible row/column slice to the frontend.
   - *Dependency choice:* `csv-core` keeps partial records across reads and writes into caller-owned buffers. Helm caps a record at 256 KiB and 1,024 columns, and parses at most 2 MiB plus one record per query. Backward jumps on sequential VFS sources reopen and skip to the nearest known checkpoint in fixed-size reads. The first row serves as a header when it has distinct, nonnumeric labels. Row offsets count data records after an inferred header.

4. **PDF rendering is strictly page-at-a-time behind an isolated, memory-capped adapter.**
   - *Rationale:* PDFs are notoriously complex untrusted inputs. Core exposes a `PdfPreviewPort` trait with explicit page count, bounded page-render size cap (max DPI/pixels), and cancellation/timeout. If the chosen backend (e.g., pure-Rust renderer or OS PDFkit/WinRT/Poppler adapter — finalized via ADR during implementation) cannot decode an encrypted or malformed PDF, Helm degrades gracefully to the existing document card without crashing.
   - *Dependency choice:* [ADR-0152](../../../../docs/adr/0152-isolate-bounded-pdf-page-rendering.md) adopts Hayro in a resource-limited worker. Page requests are one-based and return one raster or a typed fallback. Raw text and hex keep their existing viewer modes.
   - *Desktop scrolling:* F3 and Quick View share one viewport. Spacers represent pages outside the current page and its immediate neighbors. The client keeps at most three rasters and sends one page request at a time, prioritizing the current page and then the scroll direction. A file switch discards the old window and pending answers. Page controls move the same viewport used for scrolling.

## Risks / Trade-offs

- [Untrusted Markdown links (`javascript:`, `file://`, remote images) in desktop WebView] → Never pass raw HTML into `innerHTML`; render typed AST nodes with SolidJS components, block external image loads, and allow only safe link inspection/confirmation.
- [PDF native dependency weight or licensing across Windows/Linux/macOS] → Require explicit dependency/license/packaging ADR before locking in a PDF crate or OS API; keep PDF support cleanly gated behind `PdfPreviewPort` so Markdown, CSV, and regex search never block on PDF packaging.
