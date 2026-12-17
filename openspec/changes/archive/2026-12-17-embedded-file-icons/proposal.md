## Why

Executables and other files that carry their own icons — such as `.exe`, `.lnk`, `.ico`, `.cur`, `.ani`, and `.scr` on Windows, `.app` bundles on macOS, and `.desktop` launchers on Linux — currently render with a generic extension icon (for example, Windows' blank blue-bar window for every `.exe`) because ADR-0098 restricts icon lookup strictly to name-derived file types (`SHGetFileInfoW` with `SHGFI_USEFILEATTRIBUTES`). At the same time, unregistered file types on Windows (such as `.json`, `.pak`, `.bin`, and `.dat` when no app is associated) render as a harsh blank white page because `SHGetFileInfoW` returns Windows' generic "no association" stock icon instead of reporting absence, hiding Helm's own bundled file-type artwork.

We can show real per-file embedded icons for this narrow set of self-iconized files and restore crisp bundled fallback artwork for unregistered Windows types **without giving up Helm's listing speed, scroll responsiveness, or memory bounds**.

## What Changes

- **Allowlisted per-file embedded icons (local, visible-window, deferred, bounded):**
  - Introduce a separate, injectable per-file embedded-icon lookup path in `helm-platform` strictly for file types whose icon lives inside the entry itself:
    - Windows: `.exe`, `.lnk`, `.ico`, `.cur`, `.ani`, `.scr`
    - macOS: `.app` bundles, `.icns`
    - Linux: `.desktop` launchers
  - All other file types (`.dll`, `.txt`, `.html`, `.zip`, ordinary folders, etc.) stay on the existing name-only per-type lookup path (`1` lookup per distinct extension).
  - Never run on the directory listing path, never block navigation or scrolling, and never touch remote/network/cloud/archive locations. On Windows, explicitly skip UNC/network drives (`DRIVE_REMOTE`) and cloud-only placeholder files (`FILE_ATTRIBUTE_OFFLINE`, `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`, `FILE_ATTRIBUTE_RECALL_ON_OPEN`) so browsing never wakes network mounts or triggers OneDrive downloads.
  - Run extraction on a dedicated small bounded background worker pool with per-item deadlines and cancellation on scroll/navigation, backed by a dedicated byte-bounded LRU cache keyed by `(path, size, mtime, size_px)`.
  - Resolve OS paths on the desktop backend from `(tab, generation, name)` via core's mount table and drop the workspace lock immediately before any native extraction, so the webview never passes arbitrary filesystem paths and stale generations are discarded before touching disk.
- **Fix Windows `HICON` monochrome mask compositing:**
  - Composite `ICONINFO.hbmMask` when extracting Win32 `HICON` bitmaps that lack a real alpha channel in `hbmColor`, preventing legacy `.exe` and `.ico` icons from decoding as fully transparent.
- **Detect Windows' generic "no association" icon and fall back to Helm's bundled artwork:**
  - When Windows `SHGetFileInfoW` returns the system's stock unassociated-document icon (`SIID_DOCNOASSOC`) for a type lookup, treat it as `IconAnswer::None` rather than a themed icon so Helm renders its bundled category artwork instead of a blank white page.
  - Expand Helm's bundled Phosphor fallback catalog to cover common binary/data, config, and executable/script extensions cleanly when the OS has no specific icon.
- **Amend ADR-0098 narrowly:**
  - Record an ADR amending ADR-0098 to allow bounded, local-only, visible-window per-file icon extraction exclusively for the self-iconized allowlist above. General per-file association probing, arbitrary thumbnails in Details mode, and custom `desktop.ini` folder probing remain out of scope.

## Capabilities

### New Capabilities
<!-- None — this change amends existing icon and file-panel capabilities. -->

### Modified Capabilities
- `file-type-icons`: Amend the strictly name-only rule to permit bounded, local-only, cancellable per-file embedded icon resolution for the explicit self-iconized allowlist behind an injectable platform service with its own byte-bounded `(path, size, mtime, size_px)` cache; require Windows `hbmMask` compositing for non-alpha `HICON` bitmaps; and require Windows per-type resolution to report `IconAnswer::None` when the shell returns only its generic unassociated-document icon (`SIID_DOCNOASSOC`).
- `file-panel`: Extend deferred bounded icon enrichment so visible rows matching the self-iconized allowlist in local directory listings upgrade from their immediate/per-type icon to their embedded per-file icon within the same row geometry, with strict visible-window batching, cancellation/stale-delivery rejection, retained-byte caps, and expanded bundled fallback coverage for unregistered extensions.

## Impact

- **`crates/helm-platform`**:
  - Extend `src/file_type_icons.rs` (or a sibling submodule) with the injectable `EmbeddedFileIcons` port, `EmbeddedFileIconCache` (byte-bounded LRU keyed by path/size/mtime/size_px), fixed bounded worker with cancellation + timeout, `FakeEmbeddedFileIcons`, allowlist matching, Windows `PrivateExtractIconsW` / `SHGetFileInfoW` (`.lnk`) + `DRIVE_REMOTE` / offline-placeholder guards + `hbmMask` compositing + `SIID_DOCNOASSOC` detection, macOS `.app`/`.icns` adapter, and Linux `.desktop` adapter.
  - No new third-party dependencies: reuses existing `windows`, `objc2-app-kit`, and `gio`/`freedesktop` crates already in `crates/helm-platform/Cargo.toml`.
- **`apps/helm-desktop`**:
  - Backend (`src/file_type_icons.rs`, `src/lib.rs`, `src/state.rs`): add a bounded `resolve_embedded_file_icons` Tauri command that validates `(tab, generation, name)` against `ShellState` for local-only directory entries (dropping the lock before extraction), enforces batch bounds, encodes RGBA to PNG data URLs, and shares one process-wide `EmbeddedFileIconCache`.
  - Frontend (`frontend/src/panel/fileTypeIcons.ts`, `fileTypeIconCatalog.ts`, `FilePanel.tsx`): pass row-level icon keys (`per-file` vs `per-type`) for visible allowlisted rows in local directories, expand bundled fallback marks/extensions, preserve all byte caps (`ICON_DATA_BYTES`) and zero-row-motion guarantees.
- **`crates/helm-api` / `crates/helm-core` / `apps/helm-cli` / `apps/helm-tui`**:
  - No breaking changes to `helm-api` schema v1 or settings (`Row` already carries `name`, `size`, `mtime`, `is_dir`, `is_symlink`). Any local-path projection helper added on `Workspace` is internal to Rust callers and non-breaking.
- **Docs & ADRs**:
  - New ADR amending ADR-0098 upon archive; update `docs/user-guide.md` and `docs/running-helm.md` icon notes.

## Decision record

Recorded in [ADR-0207](../../../../docs/adr/0207-bounded-local-embedded-file-icons-and-noassoc-fallback.md), which narrowly amends ADR-0098 to permit bounded, local-only, visible-window embedded icon extraction for the self-iconized allowlist alongside Windows `hbmMask` compositing and `SIID_DOCNOASSOC` bundled-fallback detection.
