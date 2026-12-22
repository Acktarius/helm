# 0041. Find session is a virtual listing; chunked content; no global index

- **Status**: Accepted
- **Date**: 2026-08-02
- **Area**: helm-core / helm-cli / Phase 6 find-files
- **Amended**: 2026-12-22 — what `find.feed_to_listbox` does, and the UI follow-up
- **Related**: openspec/changes/phase-6-find-files/, ADR-0002, ADR-0007, ADR-0033,
  MVP-PLAN Phase 6 slice 6a

## Context

Panel quick filter matches names in the current listing only. Recursive TC-style
find (Alt+F7: name + optional content, jump, feed-to-listbox) must work on any
`VfsProvider` — local, archive mounts, remotes — without loading whole files or
building a project-wide index. ListingSession assumes a single-directory
`provider.list` and is the wrong host for a multi-directory walk.

## Decision

- **Dedicated `FindSession` / find engine** owns the recursive walk and hit
  table. Results expose the same bounded `query_window` → `WindowResult`
  contract as listings (a results surface that behaves like a listing).
  Workspace holds at most one active session; `find.start` replaces any prior
  session.
- **Walk is VFS-generic:** BFS/DFS over `VfsProvider::list` from a root; skip
  symlink directories (same policy as ops planning). Per-path list/read errors
  are collected without aborting the whole search unless the root list fails
  hard. Cancel token + listing-style deadlines → `EnumerationPhase`.
- **Content search is chunked reads** via `ReadHandle::read` (default 64 KiB)
  with overlap ≥ pattern length − 1; never `read_to_end` on the find path.
  MVP content match is a UTF-8/byte substring only.
- **Name matching reuses quick-filter semantics** (substring or `*`/`?` glob,
  case-insensitive). Empty name + content set → scan all regular files.
- **No global / cross-location index.** Each find is a live walk from the
  requested root.
- **Commands:** `find.start` / `find.cancel` / `find.jump` /
  `find.feed_to_listbox`; default binding `Alt+F7` → `find.start`. MVP
  feed-to-listbox selects hits whose parent equals the active pane path.
- **Ship CLI/core now; defer heavy UI chrome** (desktop/TUI results panel) to
  post-MVP. P2 path: `helm-cli find` + workspace `exec find.*` / `query find`.

## Amendment (2026-12-22): feeding shows the results, it does not select

`find.feed_to_listbox` no longer selects hits in the pane's folder. It puts the
active tab into find-results mode: a flat list of every hit of the live find
session, from any folder, in the order they were found. The tab's own listing
stays alive underneath, and any navigation leaves the results. This removes the
"incomplete across many parents" limit listed under Consequences.

The desktop and terminal find windows have shipped since, so "defer heavy UI
chrome" no longer describes the product. The other decisions stand.

## Alternatives considered

- **Reuse ListingSession for results** — rejected: session model is one
  directory list, not a recursive walk.
- **Provider-native find / OS indexes** — deferred: not portable across VFS
  providers; would fork behaviour per backend.
- **Full-file load or mmap for content** — rejected: breaks large-file budgets
  and is not VFS-generic.
- **Ship desktop results chrome in the same slice** — deferred: P2 definition
  of done is headless.

## Consequences

### Positive
- Archives and remotes inherit find without provider-specific search APIs.
- Hit windows stay bounded; content scan stays memory-bounded.
- Frontends can attach results chrome to the existing window query shape later.

### Negative
- Deep remote trees remain slow (mitigated by cancel, deadlines, partial
  results — no wall-clock CI gates).
- Feed-to-listbox across many parents is incomplete until a later slice.

### Neutral
- Regex, multi-encoding content, and binary skip heuristics remain out of
  scope for this ADR.
- Desktop/TUI find UI remains a follow-up.

## References

- Change: `openspec/changes/phase-6-find-files/`
- Spec: `openspec/changes/phase-6-find-files/specs/find-files/spec.md`
- Product loop: `openspec/changes/phase-6-find-files/scripts/e2e-find-files.sh`
- Docs: `docs/running-helm.md` § Find files
