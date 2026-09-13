## 1. Confirm predecessors and protect route behavior

- [x] 1.1 Confirm workspace-shell-redesign and workspace-operations-redesign are completed and synced; reconcile their final workspace-session/frontend/queue contracts and any landed pane-parent-entry changes before applying these deltas.
- [ ] 1.2 Inventory file-only commands, tab/history consumers, discovery bounds and existing native fixture controls; add failing regressions for catalogue command refusal, stale browse navigation and remote work holding local commands.
- [x] 1.3 Record N01–N05/N17/N19/N22 acceptance regions against NETWORKING and the latest visual contract; retain the current editor as the explicit intermediate setup path.

## 2. Implement typed routes and session migration

Implementation ordering note (September 12 preflight): establish the typed
session/data representation in 2.3 and the safe write transition in 2.4 before
exposing catalogue navigation in 2.1. Every dirty-state save currently captures
every tab's mandatory path/session; introducing Network first would fabricate
file state or lose saved tabs. API snapshot shape prerequisites from 4.1 move
with that representation; catalogue commands/queries and final API proof remain
in 4.1. Keep each task's tests and review separate, and leave any task with
pending runtime wiring unchecked. The change's scope and delivery order are
unchanged.

- [x] 2.1 Add core File/Network/Server routes, stable catalogue cursors and Network-origin tab reuse; prove opening Network preserves unrelated tabs, the opposite pane and bounded Back/Forward history.
- [x] 2.2 Guard all file operations, drag/drop, viewer/editor, terminal and selection queries in catalogue contexts; update duplicate/close/switch tab behavior and exhaustive CLI/TUI consumers without hidden ListingSession actions.
- [x] 2.3 Add version-2 session route encoding and legacy reads, including trustworthy remote endpoint/relative path; preserve file preferences, basename intent, history and active tabs while retaining current remote fallback until the recovery slice.
- [x] 2.4 Implement atomic first migration with pre-migration backup and visible unknown/malformed-version errors; test interrupted writes, old snapshots, typed-route restart and no secret persistence.

## 3. Build bounded catalogue and browse work

- [x] 3.1 Project saved/connected endpoints and nearby observations from existing canonical identities; prove alias handling, stable row IDs, exact shares and explicit multiple-mount choices.
- [x] 3.2 Implement default-64/max-256/count-only catalogue windows, retained-cache filtering, truncation and generation-aware paging; test caps and no query-time network/capacity I/O.
- [x] 3.3 Expose shared discovery status/timestamps and coalesced Refresh/view-scoped Stop; test successful empty, no filter matches, partial error and unavailable helper independently.
- [x] 3.4 Move bounded explicit share browse outside the workspace lock; preserve known shares on failure and discard stale server generations while local commands complete against a held fixture.
- [x] 3.5 Capture pane/tab/route intent in reused connect/open paths; prove late mounts update catalogue truth without replacing a moved or closed target, including multiple mount selection.

## 4. Expose and prove the shared interface

- [x] 4.1 Add route/catalogue API commands and queries with typed not-file-route/bounds errors; update schema snapshots, generated bindings and all existing frontend/CLI/TUI consumers together.
- [x] 4.2 Extend CLI workspace-session grammar to browse and open catalogue routes; use actual entry-point tests to read distinct SMB fixture markers and assert target identity, sibling preservation, history and command refusal.

## 5. Build the desktop browsing surfaces

- [ ] 5.1 Replace the expanded Locations network browser with a compact This device/Saved/Other connected switcher and pinned Browse network/Connect/Manage actions, preserving Alt+F1/F2 targets.
- [ ] 5.2 Render Network and Server in pane tabs with compact columns, stable focus, context menu, filter, Back and Refresh; remove row-expanded actions and catalogue capacity tracks.
- [ ] 5.3 Implement empty/partial/error/unsupported views, known-share retention and exact mount choice; wire every action through the existing gateway and platform capability results.
- [ ] 5.4 Adapt 25/50/75 percent splits, 1024×768 and 1280×800, long names, themes, density/icon settings, enlarged text and reduced motion; prove keyboard focus and screen-reader state labels.

## 6. Verify, document and finish

- [ ] 6.1 Run affected core/platform/API/CLI/TUI and frontend checks, scoped Clippy and formatting; use stepped/fake work assertions, not wall-clock tests or unrequested soak targets.
- [ ] 6.2 Drive N01–N05/N17/N19/N22 through the existing native harness with real bridge/core effects; capture Daylight/Night and scoped variant evidence, documenting unavailable Windows/macOS runtime coverage.
- [ ] 6.3 Compare captures with reviewed references and enumerated generated-image corrections; record actual e2e outcome and unresolved differences under design/workspace-refresh/evidence/workspace-network-browser/ before accepting goldens.
- [ ] 6.4 Update user-guide, running-helm, core-guide, session examples/schema and CLI/API compatibility notes for routes, bounds, migration and downgrade; document the temporary existing-editor/recovery behavior.
- [ ] 6.5 Update PLAN/NETWORKING/mockup coverage and AGENT-INDEX with actual status and dependency/archive links; reconcile the connections slice against the landed route contract.
- [ ] 6.6 Review and resolve findings, commit, then archive only after implementation checks and product loops pass; run archive-to-adr judgment for typed route/session boundaries and commit the archive.
