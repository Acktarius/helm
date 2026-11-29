## Purpose

Provides a bounded, cancellable, cached thumbnail grid view mode (`Ctrl+Shift+F1`) with core-owned grid navigation and selection completely off the listing critical path.

## ADDED Requirements

### Requirement: Thumbnail view decodes visible images asynchronously with strict resource caps
Helm SHALL expose `view.thumbnails_toggle` (`Ctrl+Shift+F1`) to switch the active tab between `Details` and `Thumbnails` view modes. Thumbnail decoding MUST run asynchronously off the listing path for visible window entries only, MUST cancel queued decodes immediately on navigation or scroll changes, MUST enforce image dimension/memory/file-size safety caps on untrusted images, and MUST cap its disk cache under `ui.thumbnail_cache_max_mb`. Non-image or corrupt files SHALL fall back cleanly to bundled file-type icons without panicking.

#### Scenario: Thumbnail mode keeps listing open non-blocking and caches decoded thumbs
- **WHEN** a tab switches to `Thumbnails` on a directory with JPEG/PNG images and a corrupt `.png`
- **THEN** the listing renders immediately, valid images populate bounded thumbnail handles asynchronously, and the corrupt `.png` falls back to its file-type icon without error or panic

#### Scenario: Navigation cancels pending thumbnail work
- **WHEN** thumbnail decodes are queued for `/photos` and the tab navigates to `/docs`
- **THEN** pending decodes for `/photos` cancel and never publish into `/docs`'s listing epoch

### Requirement: Grid keyboard navigation and selection stay core-owned
In `Thumbnails` mode, core SHALL maintain the grid column count reported by the viewport and translate directional cursor and Shift-range commands (`Up`/`Down` by `columns`, `Left`/`Right` by 1) over the same `EntryId` selection contract as `Details` mode.

#### Scenario: Down arrow advances by one grid row in core
- **WHEN** `Thumbnails` mode has `grid_columns = 4`, cursor is at index 1, and `cursor.down` runs
- **THEN** cursor moves to index 5
