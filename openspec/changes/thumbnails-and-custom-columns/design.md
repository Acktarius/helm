## Context

See `proposal.md` — Why and `docs/roadmap.md` R4, R9, R15. ADR-0096 and ADR-0098 establish the core rule for all enrichment in Helm: **keep enrichment completely off the listing critical path**, render the listing immediately from directory entries, and hydrate icons/metadata lazily only for visible rows. This change applies that exact rule to thumbnails, custom columns, and Git status.

## Goals / Non-Goals

**Goals:**
- Guarantee zero regression in first-usable-view time, cursor repeat latency, and 100k-entry directory browsing when thumbnails, custom columns, or Git status are enabled (P1).
- Cap memory, disk cache size, and concurrent decoder threads tightly so opening a folder with 5,000 raw/high-res photos stays smooth and responsive.
- Keep grid navigation and selection core-owned (P2) so `helm-cli` and desktop share identical cursor/selection semantics.

**Non-Goals:**
- Video frame extraction (FFmpeg) or arbitrary third-party thumbnail shell plugins in this change (standard image formats supported by Helm's image decoder: PNG, JPEG, WebP, GIF, BMP, ICO, TIFF).
- Running `git` over SFTP/SMB network mounts (Git status enrichment is strictly local-provider-only to avoid stalling remote shares).
- Full custom column scripting/plugin authoring (built-in column sets first per `docs/roadmap.md` R9).

## Decisions

1. **Thumbnails decode strictly for the visible window + small prefetch margin, with a bounded LRU cache.**
   - *Rationale:* Frontend reports its visible `[start, end)` range (already passed to `query_window`). Core prioritizes visible rows, cancels queued decodes immediately on scroll or navigation, caps decoded pixel dimensions (e.g., max 256×256) and max source file size (e.g., 50 MiB), and evicts disk cache cleanly under `ui.thumbnail_cache_max_mb` (default 256 MiB). Unreadable/non-image entries immediately display the existing bundled file-type icon without retries.

2. **Custom columns are fixed built-in sets with lazy visible-window cell hydration.**
   - *Rationale:* Column sets (`default`, `media`, `permissions`, `git`) live in core. Rows always arrive instantly with base listing fields (`Name`, `Ext`, `Size`, `Modified`); lazy cells (`Dimensions`, `Taken`, `Git`, `Attributes/Mode`) arrive asynchronously via incremental enrichment updates keyed by `(enumeration_epoch, EntryId)` (ADR-0011 / ADR-0140) so stale enrichment never lands on a new directory.
   - *Sorting:* Sorting on base columns stays instant. Sorting on a lazy metadata column is explicitly refused or only enabled after explicit user opt-in in a later change — never silently blocking directory open!

3. **Git status runs at most once per repository root per debounce window, local-only, strictly cancellable.**
   - *Rationale:* Per-file Git probing destroys performance. Core detects the enclosing `.git` root (walking up with depth limit), runs one bounded, cancellable status scan (skipping untracked-all explosion on huge repos via configurable timeout/entry cap), caches per-repo results briefly, and invalidates on watch rescan or manual refresh (`Ctrl+R`). Disabled by default (`ui.git_status_enabled = false`) unless toggled on or the `Git` column set is selected.

4. **Grid cursor movement (`Left`/`Right`) is parameterized by frontend-reported grid columns.**
   - *Rationale:* In `Details` mode, `Up`/`Down` move by 1 row. In `Thumbnails` mode, core stores the viewport's current column count (updated on resize, default 4) so `Left`/`Right` step by ±1, `Up`/`Down` step by ±`columns`, and `Shift` range selection stays 100% consistent with core's persistent anchor.

## Risks / Trade-offs

- [Decoding corrupt or decompression-bomb images (e.g., 100,000×100,000 PNG) could OOM] → Enforce strict image dimension and decoded-buffer caps before allocation (e.g., reject > 32,768 px dimension or > 64 MiB uncompressed decode buffer) and catch all decode errors as typed fallbacks.
- [Large monorepo `git status` taking >2 seconds] → Enforce a per-probe deadline (e.g., 1500 ms); if exceeded, abort cleanly and show a quiet "Git status paused (large repo)" badge rather than wedging background threads.
- [Desktop row-motion gate (ADR-0050)] → Thumbnail tiles must obey the exact same zero-row-motion rule as detail rows so scrolling and cursor movement stay instant.
