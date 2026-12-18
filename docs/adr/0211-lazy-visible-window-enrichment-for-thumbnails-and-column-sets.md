# 0211. Lazy visible-window enrichment for thumbnails and column sets

- **Status**: Accepted
- **Date**: 2026-12-18
- **Area**: Core listing, frontend API, desktop and terminal panes
- **Related**: [ADR-0002](0002-bounded-api-list-window.md), [ADR-0096](0096-desktop-file-tools-keep-enrichment-off-listing.md), [ADR-0098](0098-cache-name-derived-themed-icons-off-listing.md), [ADR-0207](0207-bounded-local-embedded-file-icons-and-noassoc-fallback.md)

## Context

Total Commander users expect a thumbnail view (`Ctrl+Shift+F1`) and extra columns such as image dimensions and attributes. ADR-0096 kept per-file thumbnails out of the listing path because they add unpredictable storage work to navigation. The listing and navigation budgets still hold. Untrusted image files must not be able to exhaust memory or crash core.

## Decision

Core attaches decorations to a `ListWindow` answer, never to the listing. `WindowResult.columns` carries the tab's column-set cells and `WindowResult.thumbnails` carries per-row thumbnail states, both aligned with the returned rows. A cell that is not ready is `pending`, and core queues background work for the visible window only.

- Two worker threads read image headers (Media) and decode thumbnails. Decoding uses the `image` crate with dimension and allocation limits, a 50 MiB file cap and `catch_unwind`. A failure becomes `unavailable` and the frontend shows the file-type icon.
- Work is local-provider only. Remote, archive and virtual locations show icons and empty Media cells.
- Each window query replaces the tab's wanted set and prunes queued jobs. Navigation, tab close and find feeds forget the tab, so stale results never publish into another folder. A finished job emits `Event::EnrichmentChanged` only for tabs that still want it. View-mode and column-set changes, and changes to the thumbnail size or default column set, emit the same event.
- Thumbnails are cached in memory only, as PNG keyed by a hash of workspace path, size, mtime and pixel size, up to `ui.thumbnail_cache_max_mb`. Frontends fetch one with `Query::Thumbnail { key }` (base64 PNG).
- Permissions cells come from the listing's own attributes, with no extra I/O. The Git set reuses the existing opt-in `vcs.git` scan.
- View mode, column set and grid width are per-tab session state. Core steps `Up`/`Down` by the grid width the frontend reports with `view.grid_columns`.
- Only a plain directory listing shows Thumbnails; find results, Trash and catalogues stay Details. The terminal UI keeps Details and says that Thumbnails view is a desktop feature.

This amends ADR-0096 for thumbnails only: they are allowed as deferred, visible-window decorations, never as listing work.

## Alternatives considered

- **A disk thumbnail cache** would survive restarts but would store image-derived data under the user's profile and need cleanup and privacy rules. Memory is enough for visible windows.
- **Separate enrichment queries (`Query::VisibleEnrichment`)** would add a second round trip and an alignment problem. Riding the window keeps cells aligned with rows and the window bounded.
- **Decoding in the webview** would bypass the VFS, the safety limits and the terminal frontend.

## Consequences

### Positive

Listing and navigation cost nothing extra; a test counts zero header reads during listing. Thumbnails and Media cells appear shortly after the rows. The CLI, the TUI and the desktop read the same cells.

### Negative

A cache miss after scrolling back redecodes, because eviction is FIFO rather than LRU. Remote folders get no thumbnails. Thumbnail PNGs cross the API as base64, which costs about a third more than raw bytes.
