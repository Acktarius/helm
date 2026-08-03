## Context

MVP-PLAN Phase 2B-ii exit requires session state (panes, tabs, cursor) in
core restoring on restart. Workspace already holds that state in memory;
`settings.toml` / `connections.toml` establish the versioned TOML + atomic
save + injectable path pattern. Desktop/`helm-cli workspace` always open
both panes on a fresh local root. Overlays are archived; Playwright is the
next locked slice.

Brainstorm locked: restore set B (paths, tabs, active side/tab, cursor,
selection, history — not sort/filter); separate `session.toml`; debounce +
flush on close; unreachable path → safe local root; Approach 1 (core
snapshot module); basename rebind; corrupt file → defaults + surfaced error.

## Goals / Non-Goals

**Goals:**

- Round-trip session state across process restart via core-owned
  `session.toml`.
- Always bootable (bad paths / corrupt file never brick open).
- Headless product loop via `helm-cli workspace --session-store`.
- Desktop attaches the store and flushes on shutdown.

**Non-Goals:**

- Playwright; sort/filter restore; Alt+F1/F2 locations menu; remote
  auto-reconnect as part of restore; multi-instance live sync; config UI.

## Decisions

1. **`session` module in `helm-core`** — mirror `settings` / `connections`:
   schema next to loader, `SessionStore::at` / `open_default`, atomic temp+
   rename. Rejected: frontend localStorage (fails P2); embedding in
   `settings.toml` (session churn thrashing prefs); op-queue journal (wrong
   abstraction).

2. **Schema v1 snapshot** — `active_side`; per pane ordered tabs +
   `active_tab`; per tab `path`, optional `cursor_name`, `selected_names`,
   `history_back` / `history_forward` as path strings. Cursor/selection are
   basenames — `EntryId` does not survive re-enumeration.

3. **Restore at open** — `Workspace::open_from_session` (or equivalent)
   builds tabs from the snapshot; each path open failure substitutes the
   caller-provided safe local root for that tab only. History stacks are
   seeded as stored (navigating a later-dead history entry fails like any
   bad navigate). After listing settles, rebind cursor/selection by name;
   missing names → absent cursor / dropped selection entries.

4. **Corrupt / unknown version** — loader returns typed errors for
   inspect/CLI. Workspace boot path catches that, uses defaults, and
   surfaces the reason (desktop non-fatal status like settings; CLI warn /
   queryable). Missing file is defaults without error.

5. **Dirty + debounce (400 ms) + flush** — mark dirty on nav, tab
   lifecycle, active side, cursor, selection, history changes. Debounce
   timer coalesces writes; `Command::SessionFlush` and workspace-close /
   process-exit paths write immediately. Capture never blocks the command
   path beyond scheduling.

6. **Minimal API** — `Query::Session` returns the current in-memory
   snapshot (or last-captured equivalent suitable for assert). 
   `Command::SessionFlush` writes now. No patch/update command — core owns
   capture from live state. Snapshot-guard + regenerate TS.

7. **CLI / desktop wiring** — `--session-store PATH` on `helm-cli
   workspace` (default `data_dir()/session.toml`). Desktop resolves the
   default path at open (soft-fail attach like settings) and flushes on
   shutdown. Product loop is CLI reopen, not Playwright.

## Risks / Trade-offs

- [Risk] Debounce loses last edits on hard kill → Mitigation: flush on
  clean close; 400 ms window is accepted (same class as settings).
- [Risk] Duplicate basenames in a directory make cursor/selection ambiguous
  → Mitigation: rebind first matching name; document; rare for MVP.
- [Risk] Restoring many tabs enumerates eagerly → Mitigation: MVP tab
  counts are small; lazy restore deferred.
- [Trade-off] Basename vs relative path for cursor — basename matches how
  users think and how listings key rows today.
- [Trade-off] History paths for unreachable dirs kept as strings — restoring
  stacks unchanged is simpler than filtering dead entries at load.

## Migration Plan

- No migration: first ship creates `session.toml` on first flush.
- Rollback: remove store wiring; delete `session.toml`; behaviour returns to
  fresh dual-pane open.

## Open Questions

- None blocking — debounce ms pinned at 400 in this design; adjust only if
  tests show chatter or lost updates.
