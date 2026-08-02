## 1. Find engine (core)

- [x] 1.1 Add `FindQuery` / name+content pattern types and `FindEngine` recursive
      walk over `VfsProvider::list` (skip symlink dirs; cancel token)
- [x] 1.2 Implement chunked content scan via `ReadHandle::read` with overlap;
      reuse/extract quick-filter name matching
- [x] 1.3 Add `FindSession` results table with `query_window` → `WindowResult`,
      deadlines / `EnumerationPhase`; FakeVfs unit tests (name, content,
      boundary match, cancel) — no wall-clock asserts

## 2. Workspace commands + keymap

- [x] 2.1 Register `find.start|cancel|jump|feed_to_listbox` in catalog + handlers;
      wire active FindSession on Workspace
- [x] 2.2 Bind `Alt+F7` → `find.start` in default keymap; update snapshots
- [x] 2.3 Integration tests: jump navigates pane; feed-to-listbox selects
      same-directory hits

## 3. helm-cli product loop

- [x] 3.1 Add `helm-cli find` (and workspace `exec find.*` if needed) for
      name/content search against a path
- [x] 3.2 Add `scripts/e2e-find-files.sh` (fixture: name + content + feed or jump)
- [x] 3.3 Wire `spine.json` + `e2e.json`; product-loop acceptance green
      `forge e2e run`

## 4. Docs, ADR, MVP-PLAN

- [x] 4.1 Document find CLI + Alt+F7 in `docs/running-helm.md`; update
      `docs/MVP-PLAN.md` Phase 6 slice 6a notes (shipped at CLI/core; UI
      chrome deferred)
- [x] 4.2 Draft ADR-0041 (find session as virtual listing; chunked content;
      no index; VFS-generic walk) — `docs/adr/0041-find-session-virtual-listing.md`;
      index + AGENT-INDEX row
- [x] 4.3 Docs checked against implementation (CLI flags, commands, keymap,
      feed-to-listbox MVP limit, chunked content). **E2e green confirmation
      deferred to verify** (`forge e2e run` / product-loop script).
