## Context

See `proposal.md` and `docs/roadmap.md` R4, R9, R15. ADR-0096 and ADR-0098 keep enrichment off the listing critical path: render the listing from directory entries at once and fill icons and metadata later, for visible rows only. This change applies that rule to thumbnails and column sets. The decision record is [ADR-0211](../../../../docs/adr/0211-lazy-visible-window-enrichment-for-thumbnails-and-column-sets.md).

## Goals / Non-Goals

**Goals:**
- No regression in first-usable-view time, cursor repeat latency or 100k-entry browsing with thumbnails or column sets on (P1).
- Tight caps on memory, decoder threads and untrusted image sizes.
- Core-owned grid navigation and selection (P2), so `helm-cli`, the TUI and the desktop share cursor and selection semantics.

**Non-Goals:**
- Video frames, shell thumbnail plugins, or thumbnails for remote, archive and virtual locations.
- User-defined columns or column plugins (built-in sets first, R9).
- A new Git probe: the Git column set reuses the opt-in `vcs.git` scan (`vcs-git-status-badges`).

## Decisions

1. **Decorations ride the window.** `WindowResult.columns` and `WindowResult.thumbnails` are aligned with the window's rows. A cell that is not ready is `pending`; core queues background work for that window only. There is no separate enrichment query, so cells cannot drift from rows and the read stays bounded (ADR-0002).
2. **Two background workers, local only, cancel by replacement.** Each window query replaces the tab's wanted set and prunes queued jobs. Navigation, tab close and find feeds forget the tab. A finished job emits `Event::EnrichmentChanged` only for tabs that still want it. Changing view mode or column set emits it too, so frontends re-read at once.
3. **Safe decoding.** The `image` crate with PNG/JPEG/GIF/WebP/BMP/ICO/TIFF decoders, `Limits` (16384 px per side, 128 MiB allocation), a 50 MiB source cap and `catch_unwind`. A failure becomes `unavailable`. Output is a small PNG (64/128/256 px long edge).
4. **Memory-only cache.** Thumbnails are cached by a blake3 hash of path, size, mtime and pixel size, bounded by `ui.thumbnail_cache_max_mb` (default 64, range 8 to 1024). A disk cache would store image-derived data in the profile and need privacy and cleanup rules. `Query::Thumbnail { key }` returns base64 PNG, usable as a `data:` URL.
5. **Column sets.** `media` reads image headers (dimensions, EXIF date) through the multi-rename image-metadata reader. `permissions` maps the listing's own attributes to letters with zero I/O. `git` adds no cells. `view.column_set` without an argument steps to the next set, so palettes can switch sets. Sorting stays on base columns.
6. **Grid navigation.** Each pane reports its grid width with `view.grid_columns { columns, pane? }`. Core moves Up/Down by that width and Left/Right by one; Left/Right are no-ops in Details. The desktop reuses its row virtualizer, giving each entry `tileHeight / columns` pixels of scroll height, and its optimistic preview and held-key paging step by whole grid rows.
7. **Session-scoped view state.** View mode, column set and grid width live on the tab for the session; they are not persisted.

## Deviations from the proposal

- No `ui.git_status_enabled` and no new Git status probe: the shipped opt-in `vcs.git` scan already gives the Git column and branch, and selecting the Git set does not turn it on. The `git-status-enrichment` capability was dropped from this change.
- Memory cache instead of an LRU memory and disk cache; default 64 MiB instead of 256. Eviction is FIFO (marked in code), adequate for visible windows.
- `WindowResult.columns` / `WindowResult.thumbnails` and `Query::Thumbnail` replace the proposed `Query::VisibleEnrichment` / `Query::Thumbnails`.
- The desktop has no per-pane column-set dropdown; the palette's **Choose Column Set** and the Settings default cover selection.
- Saving column sets in favorite view presets is not included.
- The terminal UI keeps the Details list: `view.thumbnails_toggle` there shows a notice that Thumbnails view is in the desktop app, rather than switch core into a grid the terminal cannot draw.
- Only a plain directory listing can show Thumbnails. Find-result, Trash, catalogue and unavailable tabs always report Details and ignore `view.thumbnails_toggle`: their rows are not one directory the thumbnail reader can resolve.
- The desktop grid scrolls by whole tile rows: the panel's window arithmetic counts entries per visual row (`Viewport.columns`), and every window starts on the first tile of a grid row.

## Risks / Trade-offs

- [Decompression bombs] → dimension and allocation limits before allocation, plus `catch_unwind`; covered by a 20000×1 fixture test.
- [Scrolling back after eviction redecodes] → FIFO eviction; upgrade to LRU if it shows.
- [Desktop row-motion gate (ADR-0050)] → tiles are the same row elements, laid out by CSS; `check:row-motion` passes.
