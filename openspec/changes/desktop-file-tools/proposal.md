## Why

Helm needs everyday desktop file interchange and file information tools for the R16/R17 release goals. Its fast large-directory navigation is a defining strength: these additions must preserve bounded listing work and keep optional enrichment off the navigation path.

## What Changes

- Add native file copy/cut/paste, external file drops, and file drag export. Reuse the operation engine for imports, conflicts, progress, and undo; explicitly limit OS handoffs to paths the OS can access.
- Add on-demand Properties (including permissions and link targets), Open With, and reliable Copy Path/Names, available from commands and context menus.
- Show richer file-type icons using a bounded, deferred cache with immediate existing fallback icons. No thumbnails, file-content reads, or per-entry native probes during listing.
- Add a Total Commander style extension column, using existing extension sorting and the already supplied filenames.
- Verify bounded work and navigation while optional work is delayed; retain current performance budgets.

## Capabilities

### New Capabilities

- `file-interchange`: Core-owned selection snapshots and queued file imports, native clipboard and drag handoffs, exact paths and truthful platform limits.
- `file-information`: On-demand file metadata, clipboard text exports, and explicit application handoff.

### Modified Capabilities

- `file-panel`: Deferred file-type icons, extension column, and external drag/drop behavior.
- `command-registry`: Copy Path follows the coherent selection-or-cursor export; file clipboard and information actions are discoverable.
- `frontend-api`: Bounded listing windows carry a source-session identity so file handoffs can reject replaced listings and find sessions.

## Impact

Helm API/core/platform, CLI proof paths, desktop bridge, pane rendering, keymap and context menus, TUI consumers of shared contracts, tests and API snapshots, user/developer guides, roadmap and architecture decisions. Native adapters may add focused dependencies after source/API compatibility review. No permission mutation, elevation, recursive folder-size scan, thumbnail generation, or automatic remote-file download is introduced.
