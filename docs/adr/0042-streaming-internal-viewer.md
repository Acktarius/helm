# 0042. Streaming ViewerSession; no full-file load; re-open/skip; VFS-generic

- **Status**: Accepted
- **Date**: 2026-08-02
- **Area**: helm-core / helm-cli / Phase 6 internal viewer
- **Related**: openspec/changes/archive/2026-08-02-phase-6-viewer/, ADR-0002,
  ADR-0005, ADR-0041, MVP-PLAN Phase 6 slice 6b

## Context

TC-style F3 viewing (text, hex, images) must work on any `VfsProvider` with
`capabilities().read` — local disk, archive mounts, remotes — including
multi-GB logs that must never be loaded whole into memory.
`VfsProvider::read` yields a sequential `ReadHandle` only (no seek /
`read_at`). ListingSession and FindSession are the wrong hosts for file-byte
windows. Ctrl+F3 already means `view.sort` (listing column sort) and must not
be overloaded.

## Decision

- **Dedicated `ViewerSession`** owns the open file, mode, encoding report, and
  sparse byte-offset index. Workspace holds at most one active session;
  `view.open` replaces any prior session. Window queries are bounded (CLI /
  `query view` length 50 by default) — never a whole-file payload
  (ADR-0002 spirit).
- **No full-file load on the product path:** all reads use incremental
  `ReadHandle::read` with bounded chunk buffers. `read_to_end` (or equivalent)
  is forbidden for viewer I/O. Multi-GB FakeVfs declared-size zeros prove
  only bounded buffers are allocated.
- **Re-open/skip (no VFS seek this slice):** sparse index of line starts
  (text) or fixed stride (hex). Jumping to an indexed region re-opens the
  path and skips forward to the stored byte offset; scanning past the indexed
  prefix continues forward. Extending `ReadSource` with seek / local mmap is
  deferred (not VFS-generic).
- **Modes:** `text` / `hex` / `image` / `auto`. Auto: image magic → Image;
  high NUL density → Hex; else Text. Encoding: BOM-aware UTF-8 when valid,
  else lossy UTF-8, reported on the session. Image path is metadata-first
  (magic + dimensions; optional small-file preview bytes under a size
  threshold). Best-effort syntax spans are window-local for a short
  extension list — no theme engine.
- **Commands:** `view.open` / `view.close` / `view.set_mode` / `view.goto`;
  default binding `F3` → `view.open` (distinct from `Ctrl+F3` → `view.sort`).
  `view.open` omits path → active-pane cursor file; omits mode → Auto.
- **Ship CLI/core now; defer UI chrome** (desktop/TUI viewer pane). Ctrl+Q
  quick view landed later as ADR-0043 (separate overlay session). P2 path:
  `helm-cli view` (alias `viewer`) + workspace `exec view.*` / `query view`.

## Alternatives considered

- **VFS seek / `read_at` this slice** — deferred: cross-provider contract
  change; re-open/skip is correct and portable first.
- **Local mmap for large files** — rejected: not VFS-generic (archives /
  remotes).
- **Stuff file bytes into listing rows** — rejected: wrong session model and
  unbounded memory risk.
- **Ship Ctrl+Q + desktop/TUI chrome in the same slice** — deferred: P2
  definition of done is headless.

## Consequences

### Positive
- Archives and remotes inherit viewing without provider-specific APIs.
- Multi-GB logs stay memory-bounded; frontends can attach chrome later to the
  same window/meta query.
- F3 stays discoverable via catalog + keymap without colliding with sort.

### Negative
- Re-open+skip to deep offsets in multi-GB files is slower than seek
  (acceptable for MVP; tests assert memory, not wall-clock).
- Lossy UTF-8 may mislabel legacy encodings until a detector lands.

### Neutral
- Full image decode/resize polish and syntect themes remain out of scope
  for this ADR. Ctrl+Q quick view is ADR-0043.
- Desktop/TUI viewer UI remains a follow-up.

## References

- Change: `openspec/changes/archive/2026-08-02-phase-6-viewer/`
- Spec: `openspec/specs/internal-viewer/spec.md`
- Product loop: `openspec/changes/archive/2026-08-02-phase-6-viewer/scripts/e2e-viewer.sh`
- Docs: `docs/running-helm.md` § Internal viewer
