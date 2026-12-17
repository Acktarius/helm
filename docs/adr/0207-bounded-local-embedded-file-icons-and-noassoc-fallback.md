# 0207. Bounded local embedded file icons and Windows no-association fallback

- **Status**: Accepted
- **Date**: 2026-12-17
- **Area**: Platform, core, desktop
- **Related**: ADR-0096, ADR-0098; `openspec/changes/archive/2026-12-17-embedded-file-icons/`

## Context

ADR-0098 restricted themed icon resolution strictly to name-derived per-type
lookups (`SHGetFileInfoW` under `SHGFI_USEFILEATTRIBUTES` on Windows), which
kept browsing off disk but left two visible gaps:

1. Self-iconized entries — executables (`.exe`), shortcuts (`.lnk`), icon and
   cursor files (`.ico`, `.cur`, `.ani`, `.scr`) on Windows, `.app` bundles and
   `.icns` on macOS, and `.desktop` launchers on Linux — showed only a generic
   extension icon instead of the entry's own embedded icon.
2. Unregistered extensions on Windows (such as `.json`, `.pak`, `.bin`, `.dat`)
   received the shell's blank white "no association" sheet icon (`SIID_DOCNOASSOC`)
   instead of reporting absence, masking Helm's bundled category artwork.
3. Legacy Win32 `HICON` bitmaps lacking an explicit per-pixel alpha channel in
   `hbmColor` dropped `hbmMask` without compositing it and decoded as fully
   transparent.

## Decision

Amend ADR-0098 narrowly to permit **bounded, local-only, visible-window per-file
embedded icon extraction** exclusively for the explicit self-iconized allowlist
above, while keeping every P1/P4 speed and isolation guarantee intact:

1. **Separate port, worker, and byte-bounded caches.** Keep `FileTypeIconSource`
   and `FileTypeIconCache` strictly name-only. Add a sibling
   `EmbeddedFileIconSource` trait, a separate 4 MiB `EmbeddedFileIconCache` keyed
   by `(path, kind, size_bytes, mtime, icon_size)`, and a fixed 2-thread
   `EmbeddedIconWorker` with a bounded queue, per-batch `AtomicBool`
   cancellation, and a 1 s per-item deadline. Ordinary file types never reach
   this path and executable-heavy directories cannot evict per-type icons.
2. **Strict locality and anti-hydration guards.** The desktop webview never
   passes raw filesystem paths. `resolve_embedded_file_icons` validates
   `(tab, generation)` via `Workspace::local_tab_directory_os_path` (purely
   lexical `VfsProvider::project_os_path`, rejecting remote providers, archives,
   and Find-results views) and drops the workspace lock before extraction.
   Single-component filename validation rejects traversal/separators. On Windows,
   `OsEmbeddedFileIcons` rejects UNC paths, `DRIVE_REMOTE` (caching only valid
   drive types), directories/reparse points, and cloud-only placeholder
   attributes (`FILE_ATTRIBUTE_OFFLINE`, `FILE_ATTRIBUTE_RECALL_ON_OPEN`,
   `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`), using `PrivateExtractIconsW` for
   `.exe`/`.ico`/`.cur`/`.ani`/`.scr` and bounded `SHGetFileInfoW` only for
   `.lnk`. Linux and macOS guard locality with `statfs` and `symlink_metadata`.
3. **Visible-window frontend layering.** `FilePanel.tsx` supplies an embedded
   context only when `chrome()?.provider_kind === "Local" && chrome()?.listing_kind !== "find_results"`.
   `createFileTypeIcons` schedules embedded upgrades in batches of 8 with
   separate 2 MiB caches and independent `deliveringEmbedded` backpressure so a
   slow embedded batch never delays per-type icons in a new directory.
   `EntryIcon` renders `embedded ?? per-type ?? bundled ?? generic` in the
   unchanged row box.
4. **Windows `hbmMask` compositing and `SIID_DOCNOASSOC` fallback.** Share a
   single `hicon_to_rgba` decoder that composites `ICONINFO.hbmMask` when
   `hbmColor` has all-zero alpha and decodes monochrome icons (`hbmColor == NULL`).
   In Windows per-type resolution, compare `SHGFI_SYSICONINDEX` against the
   cached `SIID_DOCNOASSOC` stock index (with sentinel fallback) and return
   `IconAnswer::None` on match so Helm displays its expanded bundled Phosphor
   category marks (`executable`, `binary`, `config`, `shortcut`, `code`, etc.).

General per-file association probing, arbitrary thumbnails in Details mode, and
custom `desktop.ini` folder icons remain outside this decision.

## Alternatives considered

- **Call `SHGetFileInfoW` without `SHGFI_USEFILEATTRIBUTES` for all files** —
  rejected; reintroduces per-file storage and shell-extension cost on ordinary
  directories.
- **Share `FileTypeIconCache` for both type and per-file entries** — rejected;
  browsing `System32` would evict ordinary per-type icons and weaken the
  type-level name-only boundary.
- **Query the Windows Registry manually to detect unregistered extensions** —
  rejected; Explorer association resolution spans `UserChoice`, `OpenWithProgids`,
  and `PerceivedType`, whereas comparing `SHGFI_SYSICONINDEX` against
  `SIID_DOCNOASSOC` reflects exact shell truth with zero disk I/O.

## Consequences

### Positive

Local executables, shortcuts, and icon files display their real embedded icons
without adding latency to directory listing or scrolling; unregistered Windows
extensions show crisp bundled category artwork instead of blank sheets; legacy
masked Win32 icons render visibly; and concurrent Windows `SHGetFileInfoW`
initialization is serialized safely with per-thread COM initialization.

### Negative

Extraction of visible local executables touches PE/ICO headers on background
workers (subject to OS/AV read latency, mitigated by the 1 s per-item deadline
and `(path, size, mtime, icon_size)` caching). Linux and macOS runtime paths
remain unit-tested rather than natively runtime-verified on this Windows host.

### Neutral

No `helm-api` schema changes, no new user settings, and no new third-party
dependencies are introduced.

## References

- [ADR-0096](0096-desktop-file-tools-keep-enrichment-off-listing.md)
- [ADR-0098](0098-cache-name-derived-themed-icons-off-listing.md)
- [Archived change](../../openspec/changes/archive/2026-12-17-embedded-file-icons/proposal.md)
