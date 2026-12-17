## Context

See `proposal.md` for motivation and scope. Currently:

- `crates/helm-platform/src/file_type_icons.rs` implements `FileTypeIconSource` and `FileTypeIconCache` strictly by name-derived `ContentType` and `IconSize` (ADR-0098). On Windows, `windows_shell_icon` calls `SHGetFileInfoW` with `SHGFI_USEFILEATTRIBUTES` on a placeholder name (`"helm.<ext>"`), which can only return the generic extension icon for `.exe`/`.lnk`/`.ico` and always returns Windows' generic blank sheet icon for unregistered extensions (such as `.json`, `.pak`, `.bin`, `.dat`).
- `windows_shell_icon` currently extracts `ICONINFO.hbmColor` and deletes `ICONINFO.hbmMask` without compositing it, causing legacy non-alpha icons to render fully transparent.
- `apps/helm-desktop/src/file_type_icons.rs` bridges batched per-type icon requests (`MAX_ICON_BATCH = 32`) into PNG/SVG `data:` URLs.
- `apps/helm-desktop/frontend/src/panel/fileTypeIcons.ts` schedules deferred visible-window batches (`ICON_WINDOW_LIMIT = 200`, `ICON_BATCH_SIZE = 16`) with immediate generic fallback, bundled Phosphor fallback (`fileTypeIconCatalog.ts`), and 2 MiB LRU byte caps (`IconDataCache`).
- Listing `Row` snapshots in `crates/helm-api` already include `name`, `size`, `mtime`, `is_dir`, and `is_symlink`, so no listing-schema or enumeration changes are needed to validate cache freshness.

## Goals / Non-Goals

**Goals:**
- Preserve P1 performance guarantees: zero additional I/O or latency on directory listing, cursor motion, filtering, or scrolling.
- Extract real per-file embedded icons only for visible local entries matching the narrow self-iconized allowlist, with strict memory, concurrency, and timeout bounds.
- Never allow the desktop webview to pass arbitrary filesystem paths for native icon extraction; resolve local paths on the backend from `(tab, generation, name)` and release the workspace lock before touching disk.
- Fix legacy Windows `HICON` transparency (`hbmMask` compositing) across both per-type and per-file icons.
- Detect Windows' stock unassociated-document icon (`SIID_DOCNOASSOC`) in per-type resolution and fall back to an expanded bundled Phosphor category catalog.

**Non-Goals:**
- Image/video content thumbnails in Details mode (covered separately by `thumbnails-and-custom-columns`).
- Custom folder icons via `desktop.ini` or `.directory` files.
- Per-file association probing for ordinary file types outside the allowlist.
- New user-facing settings or `helm-api` schema version bumps.
- Adding third-party Cargo or npm dependencies.

## Decisions

### 1. Keep per-type and per-file icon ports and caches strictly separate

- **Decision:** Keep `FileTypeIconSource` and `FileTypeIconCache` strictly name-only, and introduce a sibling `EmbeddedFileIconSource` trait + `EmbeddedFileIconCache` in `crates/helm-platform/src/file_type_icons.rs` (or a sibling submodule `embedded.rs`), alongside `FakeEmbeddedFileIcons` for tests.
- **Cache key & budget:** Key `EmbeddedFileIconCache` by `(PathBuf, u64 /* size */, Option<i64> /* mtime */, IconSize)` with its own byte-bounded LRU budget (`MAX_EMBEDDED_RETAINED_BYTES = 4 * 1024 * 1024`, ~4 MiB).
- **Rationale:** Separating the caches guarantees that opening a folder with hundreds of distinct executables (e.g., `C:\Windows\System32`) cannot evict the high-reuse per-type cache (`.txt`, `.rs`, `.png`, folder) and keeps every existing name-only invariant and test untouched.
- **Alternative considered:** Extending `FileTypeIconCache` to hold both type keys and file keys. Rejected because it mixes eviction domains and weakens the type-level guarantee that `FileTypeIconSource` never accepts paths.

### 2. Fixed bounded background worker with cancellation instead of thread-per-file

- **Decision:** Execute per-file native extraction through a small fixed background worker (e.g., 2 worker threads draining a bounded FIFO/LIFO-latest queue, with per-batch `Arc<AtomicBool>` cancellation and a per-item deadline of `1_000 ms`) rather than spawning a fresh OS thread per file as `bounded_native_call` does for rare per-type misses.
- **Rationale:** Per-type misses happen only once per distinct extension per session, whereas per-file misses can fire for every visible `.exe` during scrolling. A fixed worker avoids thread-creation churn, lets Windows initialize COM (`COINIT_APARTMENTTHREADED`) cleanly once per worker for `.lnk` resolution, and drops stale queued work in O(1) when the user scrolls or navigates away.
- **Alternative considered:** Reusing `bounded_native_call` (`std::thread::spawn` per icon). Rejected because scrolling through a directory of executables would spawn dozens of threads per second and risk thread leakage on stalled shell handlers.

### 3. Strict local-only and anti-hydration pre-checks before extraction

- **Decision:** Gate every per-file extraction behind two layers of locality checks:
  1. **Backend mount check (`apps/helm-desktop`):** Only resolve entries belonging to a local directory tab (`VfsProvider::to_os_path` succeeds; remote SFTP/FTP/WebDAV/SMB providers, archives, and cross-directory virtual feeds are skipped before dispatching any work).
  2. **Platform path & attribute check (`helm-platform`):**
     - **Windows:** Reject UNC paths (`\\server\share`, `\\?\UNC\...`); check drive type via `GetDriveTypeW` (cached per drive root) and skip `DRIVE_REMOTE` / `DRIVE_UNKNOWN` / `DRIVE_NO_ROOT_DIR`; check `GetFileAttributesW` and skip any file with `FILE_ATTRIBUTE_OFFLINE`, `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`, or `FILE_ATTRIBUTE_RECALL_ON_OPEN` (OneDrive / cloud placeholders).
     - **macOS / Linux:** Reject non-local mounts (`statfs` locality check) and non-regular files (or non-directories for `.app`), never following symlinks into unknown targets.
- **Rationale:** Prevents browsing from stalling on mapped network drives or silently downloading cloud-only executables.

### 4. Platform extraction choices for the self-iconized allowlist

- **Windows (`.exe`, `.lnk`, `.ico`, `.cur`, `.ani`, `.scr`):**
  - For `.exe`, `.ico`, `.cur`, `.ani`, `.scr`: call `PrivateExtractIconsW` at the requested pixel size (`48` px, matching `THEMED_ICON_REQUEST_PX`). It reads PE icon resources / `.ico`/`.cur` headers directly without invoking third-party Explorer shell icon-handler COM extensions, is fast, and returns sharp icons up to 48px rather than upscaling 32px bitmaps. If `PrivateExtractIconsW` extracts zero icons, return `IconAnswer::None` so the row keeps its per-type `.exe` icon.
  - For `.lnk`: call `SHGetFileInfoW` without `SHGFI_USEFILEATTRIBUTES` (`SHGFI_ICON | SHGFI_LARGEICON`) inside the bounded worker so shortcut targets and custom shortcut icon locations resolve cleanly.
- **macOS (`.app` directory bundles, `.icns` files):**
  - Call `NSWorkspace::sharedWorkspace().iconForFile(&path)` on verified local paths and rasterize into the requested `IconSize` PNG, reusing the existing AppKit resizing pipeline.
- **Linux (`.desktop` files):**
  - Perform a bounded read (max `16 KiB`) of the local regular file, parse only `[Desktop Entry]` → `Icon=`, and resolve either a theme icon name via the existing cached `freedesktop::IconThemeIndex` or an explicit absolute `.png`/`.svg` path (bounded to `256 KiB`).
- **Alternative considered:** Calling `SHGetFileInfoW` for all Windows types including `.exe`. Rejected because `SHGetFileInfoW` invokes arbitrary shell extensions and caps `SHGFI_LARGEICON` at 32px; `PrivateExtractIconsW` is safer, faster, and sharper for `.exe`/`.ico`/`.scr`.

### 5. Shared Windows `HICON` decoder with `hbmMask` compositing

- **Decision:** Extract a shared `hicon_to_rgba(hicon: HICON)` helper used by both `windows_shell_icon` and embedded extraction, backed by a pure, cross-platform-testable function `composite_icon_mask(rgba: &mut [u8], mask_bits: &[u8], width: u32, height: u32, mask_stride: usize)`.
- **Behavior:**
  - If `hbmColor` is present and at least one pixel has non-zero alpha (`alpha > 0`), trust the 32-bit ARGB alpha channel as-is.
  - If `hbmColor` is present and all alpha bytes are `0` (legacy 24-bit/DDB icon without alpha), read `icon_info.hbmMask` via `GetDIBits` and set `alpha = 0` where the AND-mask bit is `1` (transparent) and `alpha = 255` where the mask bit is `0` (opaque).
  - If `hbmColor` is null (monochrome 1-bit icon where `hbmMask` is double-height AND+XOR), decode both halves cleanly or fall back to `IconAnswer::None`.
- **Rationale:** Legacy Win32 executables frequently embed 24-bit or indexed-color icons with an all-zero alpha byte in `hbmColor`. Testing the compositing logic in a pure Rust function guarantees correctness across platforms.

### 6. Detecting Windows' generic unassociated-document icon (`SIID_DOCNOASSOC`)

- **Decision:** In `crates/helm-platform/src/file_type_icons.rs`, resolve and cache (`OnceLock<Option<i32>>`) the Windows shell's stock unassociated-document system image-list index via `SHGetStockIconInfo(SIID_DOCNOASSOC, SHGFI_SYSICONINDEX, &mut sii)` (falling back to querying a guaranteed-unregistered sentinel extension `"helm.__helm_noassoc__"` with `SHGFI_USEFILEATTRIBUTES | SHGFI_SYSICONINDEX` if `SHGetStockIconInfo` fails).
- During per-type lookup for file extensions (and `UNKNOWN_TYPE`, never `DIRECTORY_TYPE`), request `SHGFI_SYSICONINDEX` alongside `SHGFI_ICON` and compare `info.iIcon` against the cached stock index. When they match, destroy `info.hIcon` and return `Ok(IconAnswer::None)`.
- **Rationale:** Zero extra filesystem I/O, 100% deterministic across Windows versions and user icon packs (no hardcoded indices or brittle pixel comparisons), and seamlessly activates Helm's bundled Phosphor fallback artwork for unregistered extensions like `.json`, `.bin`, `.pak`, and `.dat`.
- **Alternative considered:** Checking Windows Registry `HKCR\.ext` manually. Rejected because modern Windows associations span `UserChoice`, `OpenWithProgids`, `PerceivedType`, and `DefaultIcon` indirections — asking the shell's own `iIcon` index matches Explorer's exact resolution truth.

### 7. Secure desktop bridge (`(tab, generation, name)`) and frontend layering

- **Desktop backend (`apps/helm-desktop/src/file_type_icons.rs`):**
  - Add `resolve_embedded_file_icons(state: State<'_, ShellState>, tab: u64, generation: u64, requests: Vec<EmbeddedFileIconRequest>, size_px: u32)` with `MAX_EMBEDDED_ICON_BATCH = 16`.
  - Under `ShellState` lock (microseconds only): validate `tab` and `generation` match the tab's current listing, verify the tab is a local directory listing, project its directory OS path via `VfsProvider::to_os_path` (simplified with `dunce` on Windows), and release the lock immediately.
  - Off the lock: reject any `name` that is not a single normal filename component (no path separators, no `.` or `..`), verify allowlist membership, join `dir_os_path.join(name)`, and resolve via the shared `EmbeddedFileIconCache` + bounded worker.
- **Frontend (`apps/helm-desktop/frontend/src/panel/fileTypeIcons.ts`, `fileTypeIconCatalog.ts`, `FilePanel.tsx`):**
  - Keep the existing per-type scheduler untouched for fast immediate/type icon rendering.
  - Add a parallel bounded embedded-icon pass (batch size `8`, max 1 in-flight batch per pane, separate `IconDataCache` capped at `ICON_DATA_BYTES = 2 MiB`) that only schedules visible rows matching the platform allowlist when the pane has a valid local `(tab, generation)`.
  - Key embedded results by a per-entry key incorporating scope + name + size + mtime so distinct executables with the same name in different folders (e.g. `setup.exe`) never collide, and `EntryIcon` checks `embeddedArt ?? perTypeThemedArt ?? bundledArt ?? generic`.
  - Expand `fileTypeIconCatalog.ts` with clean 256-unit Phosphor marks for `executable`, `binary`/`data`, `config`, and `shortcut` while preserving all existing category mappings (`code`, `text`, `image`, `audio`, `video`, `archive`, `pdf`, `table`) so existing tests stay green.

## Risks / Trade-offs

- **[Antivirus on-access scanning of `.exe` files]** → `PrivateExtractIconsW` reads only PE headers/resource tables, runs strictly off-listing on a bounded worker for visible rows only, and caches by `(path, size, mtime, size_px)`. Even if AV slows a single extraction, the 1s per-item deadline protects responsiveness and keeps the generic `.exe` icon visible in the meantime.
- **[Stalled shell handler on malformed `.lnk`]** → `.lnk` lookup runs on the bounded worker with a 1s deadline and local-only/non-offline pre-checks; timeouts fall back cleanly to the per-type icon without blocking listing or other panes.
- **[Cloud placeholder hydration (OneDrive / Files On-Demand)]** → Checking `FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN` before calling `PrivateExtractIconsW` or `SHGetFileInfoW` guarantees Helm never triggers background cloud downloads while scrolling.
- **[Memory pressure in executable-heavy directories]** → Separate byte-bounded LRU caches (`4 MiB` backend embedded cache, `2 MiB` frontend embedded cache) plus visible-window-only scheduling cap memory regardless of directory size.
- **[Cross-platform test coverage]** → Pure logic (allowlist matching, cache key/eviction/invalidation, mask compositing, cancellation, batch bounds, single-component name validation, frontend scheduling) is tested cross-platform; Windows native extraction (`PrivateExtractIconsW`, `.lnk`, `SIID_DOCNOASSOC`, `hbmMask`) will be runtime-verified directly on the Windows host; Linux/macOS native adapters compile cleanly and keep existing unit-test patterns (noting any platform without native host runtime verification).
