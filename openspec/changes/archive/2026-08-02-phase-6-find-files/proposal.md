## Why

Phase 6 starts with the daily-driver TC find loop (Alt+F7): name + optional
content search across any VFS location, streaming into a results surface that
behaves like a listing. Without this, Helm cannot match the TC core loop exit
criteria for find files, and archives/remotes cannot inherit search for free.

## What Changes

- Add a **VFS-generic FindEngine / FindSession** in core: recursive walk via
  `VfsProvider::list`, cancel + deadlines, optional content scan via chunked
  `ReadHandle::read` (no full-file load).
- Stream hits into a **virtual listing** results surface exposing bounded
  `query_window` → `WindowResult` (Enter jumps; feed-to-listbox selects hits).
- Register commands `find.start` / `find.cancel` / `find.jump` /
  `find.feed_to_listbox` and bind **Alt+F7** in the default keymap.
- Ship `helm-cli find` (and/or workspace `exec find.*`) plus FakeVfs tests and
  a fixture-backed product-loop e2e (`forge e2e run`).
- Docs + MVP-PLAN Phase 6 slice 6a notes; ADR for find-as-virtual-listing +
  chunked content search.

**Not in this change:** regex content, encoding detection, provider-native find
fast paths, desktop/TUI results chrome, global cross-location index, F3 viewer.

## Capabilities

### New Capabilities

- `find-files`: Recursive name (+ optional content) search over any
  `VfsProvider`, cancel/deadlines, streaming results as a windowed virtual
  listing, jump + feed-to-listbox, CLI product loop.

### Modified Capabilities

- `command-registry`: Register `find.*` command ids with schemars args and
  palette-friendly titles.
- `keymap`: Default binding Alt+F7 → `find.start`.

## Impact

- **Crates:** `helm-core` (find engine/session, workspace wiring, catalog),
  `helm-api` (query/args shapes if needed), `helm-cli` (find subcommand / e2e),
  `helm-testkit` only if FakeVfs helpers are required; docs/ADR/MVP-PLAN.
- **Downstream:** frontends later bind results chrome to the same window API;
  P2 done via `helm-cli`.
- **Deps:** reuse existing listing filter/glob matchers and ops walk symlink
  policy — no new search index DB.

## Decision record

This change is recorded as ADR-0041
(`docs/adr/0041-find-session-virtual-listing.md`) — FindSession as a virtual
listing results window; chunked content search; VFS-generic walk; no global
index.
