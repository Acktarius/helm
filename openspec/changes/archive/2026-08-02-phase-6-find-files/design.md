## Context

Listing sessions already stream directory entries into a columnar table with
bounded `query_window` → `WindowResult` (ADR-0002/0007/0033). Panel quick filter
matches names in the current listing only. Recursive find does not exist.
`VfsProvider::list` is single-directory; ops planning already walks recursively
and skips symlink directories. Content must use chunked `ReadHandle::read` to
honour large-file budgets.

## Goals / Non-Goals

**Goals:**

- Core-owned FindEngine/FindSession: recursive list walk, name patterns
  (substring/glob, case-insensitive like quick filter), optional UTF-8 content
  substring via overlapping chunk reads, cancel + deadlines →
  `EnumerationPhase`.
- Results surface with WindowResult query semantics (virtual listing).
- Commands + Alt+F7; helm-cli product loop; FakeVfs tests (no wall-clock CI).
- Docs + MVP-PLAN 6a; ADR.

**Non-Goals:**

- Provider-native find APIs / indexes.
- Regex, multi-encoding content search, binary heuristics beyond UTF-8.
- Desktop/TUI chrome.
- F3 viewer / Ctrl+Q / multi-rename (later Phase 6 slices).

## Decisions

### 1. Dedicated FindSession (not ListingSession reuse)

**Chosen:** Separate FindEngine + results table exposing the same window wire
shape. ListingSession assumes `provider.list(path)` for one directory.

**Rejected:** Stretching ListingSession; provider-level `find` (deferred).

### 2. Recursive orchestration in core

**Chosen:** BFS/DFS over `list`; skip symlink directories (match ops walk);
per-path list/read errors collected without aborting the whole search unless
root list fails hard.

**Rejected:** Changing `ListOptions` to recursive for all providers.

### 3. Content scan = chunked read with overlap

**Chosen:** Fixed-size buffers (e.g. 64 KiB) with overlap ≥ pattern length − 1;
never `read_to_end` on the find path.

**Rejected:** Full-file load; memory-mapping (not VFS-generic).

### 4. Name matching = quick-filter semantics

**Chosen:** Reuse/extract listing FilterMatcher / glob_match (`*`/`?`,
case-insensitive substring when no wildcards). Empty name pattern with content
set means “all regular files”.

### 5. Results as virtual listing tab/session

**Chosen:** Workspace holds an active FindSession; `Query::ListWindow` on the
results tab (or dedicated find query) returns WindowResult. `find.jump`
navigates the active pane to the hit’s parent and places cursor on the file.
`find.feed_to_listbox` selects result entries that share the active pane’s
current directory; other hits remain listed for jump (document MVP limit).

### 6. CLI surface

**Chosen:** `helm-cli find --root … --name … [--content …]` for one-shot plus
workspace `exec find.start` for sessioned tests. E2e asserts domain hits /
selection, not pretty-print strings alone.

## Risks / Trade-offs

- [Deep remote trees are slow] → Deadlines + cancel; streaming partial results;
  no wall-clock CI gates.
- [Content scan of huge binaries] → Chunked scan; MVP UTF-8 substring only;
  DEFER binary skip heuristics.
- [Feed-to-listbox across many parents] → MVP selects same-directory hits;
  full multi-dir selection is DEFERRED.
- [Duplication with ListingSession batching] → Keep FindSession thin; share
  table/window types where practical.

## Migration Plan

Greenfield feature. No data migration. Archive → ADR for architecture.

## Open Questions

None for MVP — user waived approvals with recommended design locked.
