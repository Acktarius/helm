## 1. Reconcile foundations and freeze contracts

- [x] 1.1 Confirm workspace-find-redesign (8a) and its network predecessors are completed and synced; reconcile final connection IDs, route generations, tab targeting, settings, keymap and API version policy before implementation.
- [x] 1.2 Reproduce current basename overwrite and capture current native hotlist behavior; add failing regressions for distinct `src` folders, source-selection preservation and inactive-pane Add/go.
- [x] 1.3 Freeze v2 record/target/group schema, documented size bounds, lossless local-path representation, command IDs and typed action/query/errors; confirm existing lock primitives and ADR-0078 amendment scope without adding a dependency implicitly.
- [x] 1.4 Inventory existing CLI/native/SFTP harness entry points and actual platform coverage; map every acceptance seam below and report any new-infrastructure need before building it.

## 2. Deliver durable favorites and migration

- [x] 2.1 Test then implement stable record/group IDs, duplicate labels, alias/slot validation, supported target variants and documented file/field/count limits; retain unresolved legacy routes for repair.
- [x] 2.2 Test then implement versionless/v1 migration under a transaction, exclusive pre-migration backup and persistent IDs; preserve names/paths/order and same-target legacy aliases across fresh-process restart.
- [x] 2.3 Implement cross-process serialized reload/validate/write with bounded off-workspace-lock wait, unique temporary siblings, expected revisions and atomic replacement; test interleaved writers, busy state, backup/write/replace failure and stale temporary files.
- [x] 2.4 Implement captured Add, ID-addressed edit/remove/reorder, one-level group administration and bounded revision-checked Undo; test same-target no-op, distinct same-label paths, alias/slot conflicts and group removal to Ungrouped.
- [x] 2.5 Implement cached-store invalidation/refresh and stale-editor conflicts; preserve last valid data on load failure, keep mutations unavailable until recovery and prove ordinary search does not reread storage.
- [x] 2.6 Ship v2 TOML/schema/examples, migration/rollback documentation and unchanged default/HELM_HOTLIST_FILE resolution; test old-version rejection and limit failures without data truncation.

## 3. Expose the shared API and headless management

- [x] 3.1 Add paged Query::Hotlist and typed favorite mutation results/revisions; register management/group/Undo commands with availability and frozen argument schemas, retaining hotlist.add/hotlist.go entry IDs.
- [x] 3.2 Add unambiguous legacy name lookup and typed ambiguity/conflicting-ID-name errors; update the wire compatibility/version narrative, schema/catalog snapshots and generated TypeScript deliberately.
- [x] 3.3 Update CLI grammar/output and exhaustive TUI/shared consumers for paged records and durable/unresolved targets; keep unsupported terminal presentation truthful until order 9.
- [x] 3.4 Drive CLI add/query/edit/group/reorder/remove/undo and a fresh-process reload through shared dispatch; assert IDs, paths, order, unchanged disk folders and typed conflict/no-store failures.

## 4. Implement bounded folder search and session recents

- [x] 4.1 Test then implement full-collection matching/ranking, direct-match preference with fuzzy fallback, deterministic ties, typed-target deduplication and All/Favorites/Recent/Open tabs source metadata.
- [x] 4.2 Implement revision/query-aware pagination, 50 default/200 maximum windows, 1,024-byte query validation and existing-tab result identity; prove matches beyond the first page and stable source badges without provider calls.
- [x] 4.3 Implement 200-entry session-only successful-visit accounting, Clear recent and navigation.record_recent_folders default true; expose existing settings UI/CLI controls and examples, preserving tab history and excluding failed/cancelled/passive visits.
- [x] 4.4 Add CLI search/page/filter/clear/disable product loops and core fixtures for Unicode/case-sensitive logical paths, duplicated source identities, empty/large collections and stale query revisions.

## 5. Implement explicit paths, completion and pane targets

- [x] 5.1 Extend shared path parsing for explicit native/relative/home/remote forms with captured folder context and typed unsupported/non-folder/secret-bearing input errors; preserve ordinary text as search.
- [x] 5.2 Build asynchronous bounded local-parent completion with cancellation/generations, bounded pending work and truthful incomplete coverage; test huge parents, old responses and no workspace lock held across provider I/O.
- [x] 5.3 Implement common activation for current/new/other/other-new targets and exact existing-tab switching with captured IDs/route generations; test source focus/selection, same-folder no-op and local failure without extra tabs.
- [x] 5.4 Test and implement closed/moved/navigated target refusal, cancelled/late intents and repeated activation coalescing; verify successful acceptance versus actual remote listing outcomes.
- [x] 5.5 Add CLI product loops for every target mode, exact destination listing/cursor/history and unchanged opposite/source state; exercise invalid paths and completion cancellation through the public API.
- [x] 5.6 Expose pick-only resolution for results, favorite IDs and explicit paths (the destination-form seam for favorites-as-destinations F1); test that it returns typed targets and typed errors while panes, tabs, selections, history, recents and connections stay unchanged, and cover it in a CLI loop.

## 6. Resolve durable remote favorites

- [x] 6.1 Test then implement saved-connection-ID plus provider-relative-folder resolution through existing connection/trust/sign-in/recovery; reject runtime mount identity as durable storage and preserve renamed references.
- [x] 6.2 Wire shared Save connection before saving an unsaved remote folder; retain drafts and separate connection/favorite persistence outcomes, with cancellation and retry avoiding duplicate records.
- [x] 6.3 Add repair for forgotten connections, unresolved legacy targets and inaccessible folders; distinguish disconnected, missing and authentication failure without probing on picker open or auto-removing records.
- [x] 6.4 Prove fresh-process favorite restore and reconnect under a changed runtime mount through CLI/SFTP fixtures, asserting exact deep-folder contents, stale-target refusal and unchanged source selection; test partial store failure separately.

## 7. Build the desktop picker and manager

- [x] 7.1 Retarget the existing toolbar Favorites button (it replaced New folder on 2026-09-29), add the per-pane star-and-chevron, Locations cross-link and explicit folder/current-path context action through the gateway; test inactive capture and virtual-route availability, preserving existing navigation entrances.
- [x] 7.2 Replace the generic Hotlist body with search-first anchored/centered dialog, source filters, bounded result rows and fixed footer; retain stable selection, distinguishing/full paths and core-owned ranking without complete-store frontend copies.
- [x] 7.3 Wire all Open modes, explicit existing-tab switching, Copy path, fixed-ID quick keys and live binding hints; audit Ctrl+Enter/Alt+Enter conflicts natively and retain visible alternatives.
- [x] 7.4 Implement combobox/listbox semantics, IME/text editing, local completion/Tab behavior, focus confinement/return, nested Escape and outside-click suppression; test late replies, removed selection and repeated activation.
- [x] 7.5 Implement Add current persisted feedback/Edit/Undo and separate searchable manager with label/path/group/alias/quick-key fields, keyboard/pointer reorder and group administration; protect dirty drafts with explicit Save/Cancel.
- [x] 7.6 Implement field-local conflicts, store/load/save/limit errors, empty/single/no-match states and shared remote/missing/stale-target recovery; preserve queries/drafts and distinguish acceptance from listing success.

## 8. Verify, document and finish

- [x] 8.1 Run affected core/store/API/CLI/TUI and desktop tests, scoped Clippy, rustfmt and frontend checks; use only affected non-soak integration targets and account for pre-existing failures separately.
- [x] 8.2 Extend existing native acceptance for Ctrl+D and every GUI entrance, save/restart/edit/remove/undo, new/other pane selection preservation, paths/completion, remote repair and input races; assert domain state, not printed success.
- [x] 8.3 Capture and inspect empty/single/large/search/manager/error/recovery states in Daylight/Night with Dark/System, 1280×800/1024×768, 25/50/75 splits, density/icon variants, high DPI/enlarged text and reduced motion; verify keyboard/screen-reader focus and obtain visual acceptance before creating regression goldens.
- [x] 8.4 Measure cold/warm picker and search latency with 1,000 favorites on recorded reference hardware against proposed 100/50 ms warm p95 goals; prove zero provider calls for warm search and bounded completion work while transfers/listings stay responsive, without changing existing P1 gates.
- [x] 8.5 Update user-guide, running-helm, TC/keymap docs, config/schema examples, API snapshots, PLAN/AGENT-INDEX and order 9 handoff; record actual headless/native e2e evidence and platform limits under design/workspace-refresh/evidence/workspace-favorites-navigation/.
- [x] 8.6a Add a failing regression and fix the group editor retaining its observed revision while a dirty group name survives an external store update; preserve the draft and report revision conflict rather than overwriting external changes.
- [x] 8.6b Add failing remote address round-trip regressions and percent-encode URI components in displayed/copied SFTP and SMB destinations, preserving exact typed target identity without network or pane side effects.
- [x] 8.6 Review and fix findings and assemble the verified closure for final independent review; finish with the correction commit, archive, stable favorite identity/transaction/navigation ADR judgment and archive commit after READY.

Implementation verification: [e2e.md](e2e.md) and the linked evidence record
78 local native checks and ten remote checks against the same release executable,
plus passing scoped Rust/frontend checks and CLI domain loops. Captures were
inspected, including enlarged text and native WebView device-scale emulation.

Production visual acceptance was delegated to the implementing agent by the
user on October 7, 2026, with instructions to use recommended decisions and
continue through TUI and copy/move. The agent inspected the native picker,
manager, enlarged-text, empty, search and remote-repair captures and accepted
the production composition. No regression golden has been created. Actual
screen-reader speech, OS per-monitor DPI
transitions, Linux/macOS native UI and live SMB execution remain documented
platform limits. The independent implementation review's findings are fixed
and separately approved. Final independent review and the correction commit
precede archive and ADR judgment in the closure pass.

Both production corrections have independent approval, and full non-soak Rust
workspace/frontend tier-3 passed. The current complete CLI/native loop is green
(eleven CLI tests, 78 local checks, ten remote checks), including CLI override,
fixture-owned WebView2 profiles and measured Locations dismissal readiness.
Task 8.6 finished October 7: focused final review READY, correction/evidence
commit `4e02d31c`, all tasks complete, six capability deltas verified already
synced and archived with `--skip-specs`. ADR-0119 amends the stable identity and
transaction policy; ADR-0120 records bounded navigation/captured intents. The
archive and ADR/documentation updates form the separate archive commit.
