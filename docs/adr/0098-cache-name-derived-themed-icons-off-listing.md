# 0098. Cache name-derived themed icons off listing

- **Status**: Accepted
- **Date**: 2026-09-06
- **Area**: Platform, desktop
- **Related**: ADR-0096; `openspec/changes/themed-file-icons/`

## Context

ADR-0096 rejected per-file native icon lookup and thumbnails because they add
unpredictable storage work while navigating large directories. Bundled outlines
avoid that cost but omit the system theme's recognisable colours. Filename-only
type inference separates the depicted file from the icon resource: many files of
one type can reuse a single lookup without opening or inspecting those files.

## Decision

Amend ADR-0096 only to permit cached, name-derived **per-type** icon-theme lookup
off the listing path. Keep immediate generic and bundled fallback artwork, bounded
visible-window scheduling, duplicate coalescing, stale-delivery rejection, and
bounded retained bytes. Coalesce in-flight requests and reuse resident types
across panes, allowing re-delivery after eviction. The original once-per-session
wording conflicted with eviction and unlimited browsing; do not retain unbounded
seen-type history or permanently disable enrichment after a cap fills.
Never make listing wait for icon enrichment. Per-file
association lookup, executable-embedded icons, thumbnails, and path-specific
folder variants remain rejected.

Use GIO's filename-only content-type guess on Linux, passing a null data pointer,
and resolve theme resources through a worker-safe Freedesktop index. GTK's theme
API requires its main thread; it is not called from background workers. Windows
uses `SHGetFileInfo` with `SHGFI_USEFILEATTRIBUTES`; macOS uses extension-derived
AppKit type artwork. Only theme resources may be read, never the file depicted.

Keep icon size independent of density. Schema-v1 `ui.icon_size` accepts small,
medium (default), or large; rendering clamps it inside the unchanged row box.

## Alternatives considered

- **Keep bundled outlines only** — predictable but cannot follow the user's theme.
- **Probe each file or generate thumbnails** — still rejected by ADR-0096; work
  scales with files and storage latency rather than visible type variety.
- **Call GTK IconTheme from workers** — violates GTK's main-thread ownership.
- **Expose theme paths through a custom web protocol** — unnecessary filesystem
  surface when bounded image bytes can be delivered through the existing bridge.

## Consequences

### Positive

Deterministic cache and scheduler tests cover shared-type lookups, nonexistent
names, explicit absence, byte eviction, and stale delivery. The platform cache is
bounded to 2 MiB and the bridge accepts at most 32 types per request. Frontend
shared results, each pane cache and each visible-art map each have a 2 MiB
retained-string budget, charged at two bytes per UTF-16 code unit plus 64 bytes
per entry. Independent entry caps bound absence records; in-flight promises stay
separate from evictable images so overlapping panes continue to share requests. Icon sizing
changes presentation without changing listing or row height.

### Negative

Icons differ across installed themes and operating systems; Helm cannot guarantee
contrast for system artwork. Windows RGBA artwork is encoded as bounded PNG data before webview delivery.
Windows and macOS runtime behavior requires native
host verification; Linux evidence does not imply cross-platform visual parity.

### Neutral

Fallback is normal operation, including unsupported image formats or decode
failure. The theme index is process-cached; this change does not add live theme
watching. The shared settings addition leaves API schema version 1 unchanged.

## References

- [ADR-0096](0096-desktop-file-tools-keep-enrichment-off-listing.md)
- [Change design](../../openspec/changes/archive/2026-09-06-themed-file-icons/design.md)
- [Verification](../../openspec/changes/archive/2026-09-06-themed-file-icons/verification.md)
