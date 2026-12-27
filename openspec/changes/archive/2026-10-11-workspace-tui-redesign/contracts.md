# Terminal contract map

Verified October 8, 2026 for task `1.2-contract-map` against API 0.2.0 at
HEAD `12958a372c209e3f57bb9aa2f25cb787dd02003e`. This maps the
[T01–T08 design](../../../../design/workspace-refresh/TUI.md) and Favorites to
actual source contracts, following [predecessor reconciliation](reconciliation.md).
It records implementation needs; it does not claim the new presentation is wired.

`Query::` and `Command::` below name actual enum variants. Quoted command IDs
use `Command::Execute { id, args }` with the registry's typed argument schema;
they are not invented command-enum variants. All production terminal dispatch
and queries pass through `App` and `ShellState` into shared core/ops. Providers
own I/O and recovery; shared stores own persistence.

## Screens, reads and actions

| Surface | Actual shared reads and authoritative fields | Actual actions | Terminal production owner / work remaining |
| --- | --- | --- | --- |
| T01 Workspace | `Query::Workspace`: active side, tabs, typed routes, quick-view flag. `ListWindow { tab, offset, len }`: bounded `WindowResult`, cursor, source/generation, totals, completeness/phase/error; `Row`: name, size, kind/hidden/symlink, mtime, selected, pending_cut, entry_token. `PaneChrome { tab }`: path, breadcrumbs, provider, capacity, sort/filter, listing kind. `SelectionSummary { tab }`: selected/hidden counts, known bytes, unknown sizes, revision. | `panel.switch`, `panel.swap`, `nav.enter/parent/root/refresh/open_in_other_pane`, `tab.new/activate/close/close_others/next/prev`, `cursor.*`, `select.*`, `view.sort`, `nav.quick_filter`, `ui.quick_filter_open`; typed `NavigateRoute` and `SetCatalogueCursor` for non-file routes. | `app.rs`: `handle_chord`, `route_resolved_command`, pane construction / `query_list_window`, `open_quick_filter`; `layout.rs` and `window.rs` own geometry/scroll. Tasks 2–3 make final body rectangles authoritative, align columns, retain independent cursor/selection/pending-cut markers, and avoid file queries on non-file routes. |
| T02 Jobs / details | `QueueSummary`: counts, active/history totals, featured IDs, unreviewed issue total, order generation. `QueueWindow { view: Active/History, offset, len }`, addressed `Job { job }`, `TransferDetail { job }`, `FileOutcomeWindow { job, offset, len }`, `JobErrors { job, offset, len }`, `Undo`. Match `JobInfo.generation` and `Observation.generation`; detail gives route, phase, units, known/unknown total, current item, outcomes, measured timing and waiting reference. | Typed `PauseJob`, `ResumeJob`, `ResumeRecovered`, `CancelJob`, `ResolveConflict { job, decision, apply_to_all }`, `AcknowledgeIssues { job, version }`; `queue.panel_open`, `queue.resume_recovered`, `file.undo`. | `app.rs`: `open_jobs_panel`, `handle_jobs_key`, `run_job_command`, `query_job`, `query_job_errors_window`, `query_undo`; `queue.rs` selects state-valid actions. Incumbent `query_jobs` still reads compatibility `Query::Jobs`. Tasks 5.1–5.4 replace that whole-queue read with summary/pages and add visible selected-job details, Active/History, acknowledgement and recovery. |
| T03 Dialogs | Captured workspace/tab/source and selected/cursor identities from T01. `RenameTargetValidate { tab, index, generation, source_id, entry_token }` returns same-object validation. `Job.parked_on` supplies only source path, destination, existing size and existing directory flag. Typed `ApiError` supplies confirmation reason/target and refusals. | `file.mkdir` (`NameArgs`), `file.rename` (`RenameArgs`), `file.trash` (`TrashArgs`), `file.delete_permanent` (`DeletePermanentArgs`); typed addressed `CancelJob` / `ResolveConflict`. | `mode.rs`: `UiMode::NamePrompt`, `ConfirmDelete`, `Conflict`; `app.rs`: `execute_or_confirm`, `handle_name_prompt_key`, `handle_confirm_delete_key`, `handle_conflict_key`. Tasks 4.1–4.3 capture/validate targets, keep drafts and full safety text, and retain y/n, safe initial focus and Escape without conflict resolution. See capture requirements below. |
| T04 Find | `FindStatus { session }`: session/generation, scanned/total, phase, outcome/failure, submitted criteria and coverage. `FindResults { session, view, offset, len }`: stable hit IDs, view generation, collected/filtered totals, filter/sort/direction and cursor identity/position. `FindSkipped`, `FindPreview { session, hit }`, `FindExtensionGroups`, `SavedSearches`, `SavedSearch { name }`, `RecentSearches`, `RecentSearch { index }`. | `find.start/cancel/stop/refine/set_cursor/jump/feed_to_listbox/close_results`, `find.saved.save/rename/delete`, `find.recent.clear`. Stable actions use typed `FindJumpArgs` / `FindSetCursorArgs` session+hit; `FindRefineArgs` owns result filtering/sort; `FindCloseResultsArgs` optionally addresses a tab. | `app.rs`: `open_or_resume_search`, `handle_search_key`, `query_find`, `refresh_visible_search`; `search.rs` owns form/results presentation. Current `query_find` already uses `FindStatus` + `FindResults`. Task 6.1 and Expanded Find handoff add complete criteria, saved/recent drafts, preview and skip coverage. Loading a saved/recent draft starts nothing. Hide stops terminal polling; Escape cancels; close-results restores only the addressed fed tab and retains search. |
| T05 Viewer / quick view | `View { offset, len }` and `QuickView { offset, len }` return `ViewResult`: file path/size, resolved mode/encoding, bounded text/hex/image payload, optional search/navigation state. Search has generation, criteria, phase, byte progress, wrap, one active match and typed failure; text windows contain only local match spans. | `view.open/close/set_mode/goto/goto_line/search/search_next/search_previous/search_clear/quick_toggle`; typed `ViewTarget::View/QuickView` in search/line arguments. `view.goto` accepts a zero-based text-line or hex-row window offset, not raw bytes. `view.goto_line` accepts a one-based line, while returned `ViewNavigationState.target_line` is zero-based. | `app.rs`: `handle_viewer_key`, `handle_viewer_goto_key`, `dispatch_and_refresh_view`, `query_view`, `query_quick_view`, `sync_quick_view`; `viewer.rs` owns offsets/clipping. Task 6.2 adds shared search and line controls while retaining viewport reads and underlying pane restoration. No whole-file or frontend search engine. |
| T06 Locations / Network / Connections | `Locations`, `NetworkShares`, `DiscoveredLocations`, `DiscoveryStatus`, `SmbMountAssistance`, `NetworkCatalogue { view, query }`; `PaneRoute::File/Network/Server/Unavailable`. Catalogue rows have stable ID, protocol/endpoint, saved nicknames, mounts, observation/time and explicit capabilities/reasons. `Connections` exposes stable record IDs; `ConnectionRecord { id }` adds record-specific truth. `ConnectionAttempts`, `ConnectionAttempt`, `ConnectionAttemptSubscribe`, `RecoverySnapshot`, `RestoreSnapshot` expose addressed typed stages/outcomes/generations. | `locations.list/open/browse_network/browse_shares/discover/refresh_discovery/stop_discovery/disconnect/open_smb_assist`; `connections.create/update/rename/forget`; `connections.attempt.begin/cancel/open/retry_save/retry_keychain/retry_listing/retry_open`; typed `NavigateRoute`, `SetCatalogueCursor`, `StopRecoveryAttempt { path, attempt, window }`. Legacy `connections.save/delete/connect` and `locations.connect` remain shared adapters. | `app.rs`: `open_locations_picker`, `handle_locations_key`, `handle_connections_key`, `refresh_connections`, `refresh_attempt_notice` and route rendering; `locations.rs` / `connections.rs` own retained presentation. Tasks 6.3–6.5 complete stable-record editor and route/attempt/recovery presentation. Preserve split connection/open/save/keychain outcomes, explicit credential consent and changed-key refusal. Retry stays provider-owned; ordinary job cancellation remains job-scoped. |
| T07 Settings | `Settings`: typed ui/keymap/tools/viewer/panel/safety/find/navigation snapshots; `Commands { query }` and `ResolveChord { sequence }` read the effective terminal keymap. `ShellState.settings_error/keymap_error` preserve startup load diagnostics. | Typed `UpdateSettings` optional fields; `RebindKey { chord, command }`, `UnbindKey { chord }`, `ResetKeymap { chord }`; UI entry `ui.settings_open`. `RebindKey` answers `QueryResult::KeymapRebound` with displaced IDs. | `state.rs`: shared store attachment and terminal/preset/user keymap composition; `app.rs`: existing `query_theme`. `UiMode` currently has no Settings mode. Tasks 7.1–7.2 add presentation and same-process keymap recomposition after mutation, using core's existing composition functions. Preserve unnamed settings and desktop density/icon values. Display Daylight but persist `light`; preserve `system/dark/light/night-helm`. |
| T08 Help / Commands | `Commands { query }` returns IDs, titles, description, category, every live binding and args schema; `ResolveChord` uses the composed terminal map. The catalogue is a fixed registered set, not a paged directory. | `ui.help_open`, `palette.open`; selected actions execute through existing shared command dispatch or their actual typed settings/job variants. Mode-local actions have their own explicit hints. | `palette.rs`: `PaletteState::query`; `app.rs`: `open_palette`, `handle_palette_key`, `refresh_palette_filter`, `route_resolved_command`. `UiMode` currently has no Help mode. Tasks 7.3–7.4 add Help/category/unassigned/details and Keymap return state, and retain truthful refusal for unsupported terminal actions or missing argument prompts. |
| Favorites extension | `FolderSearch { query }`, `FolderContext { pane }`, `FolderFavoriteDraft { source }`, `FolderOpen { intent }`, `FolderCompletion { intent, generation }`, paged `Hotlist { offset, len, expected_revision, filter }`, `Favorite { id }`. Search provides typed availability/targets, stable result/favorite/tab IDs, store/query revisions, total/more, quick-key assignments and shared picker binding hints. Context contains source/other pane, tab and route generation. | `hotlist.add/go/edit/remove/reorder/group_save/group_remove/group_reorder/undo/refresh/manage_open`, `folders.open/resolve/complete/cancel/recent_clear`. Use `FolderOpenArgs` captured context/mode/intent/existing-tab identity; `FavoriteMutationArgs` expected revision + mutation; `FolderCompletionArgs` intent/generation/context/window. | `state.rs` already attaches the shared Hotlist store; `app.rs::route_resolved_command` truthfully refuses parameterless picker/manager actions pending order 9. Tasks 6.6–6.8 replace that refusal with picker and separate management modes. Core retains ranking, recents, durable remote targets, revision/Undo and completion; TUI supplies terminal-safe named actions and dirty drafts. `folders.resolve` stays pick-only for the later copy/move dialog seam. |

## Window and identity rules

- Every content-window length comes from the final visible body rectangle. Below a
  useful minimum, issue no content-window query. Status/count-only reads are a
  separate shared capability, not a reason to send zero-length content reads.
- `QueueWindow` and `FileOutcomeWindow` require explicit lengths, allow count-only
  zero and reject lengths over `MAX_ROW_WINDOW_LEN = 128`. `JobErrors` is also an
  explicit offset/length read. Summary is fixed-size; `featured` contains at most
  two IDs, not every issue. Attention is `unreviewed_issue_total +
  counts.awaiting_decision`. Pair detail with job generation; do not mix unrelated
  job percentages. Overall done counters come from `JobInfo.progress`; denominator,
  phase/units and current-file work come from coherent `Observation`. Missing timing,
  unknown work totals, unavailable detail and expired file rows stay distinct.
- `FindResults` defaults to 50 and clamps at 500, rather than returning a bound
  error. `FindSkipped` clamps at 200 and retains at most 10,000 reasons. Preview
  scans at most 256 KiB, with three context lines, 512-byte lines and at most 16
  spans per line. Criteria bound roots to 16; saved entries to 100; recents to 10.
  Session + hit is action identity; view generation pins pages. Numeric position
  is presentation, never a substitute for that identity.
- `NetworkCatalogue` defaults to 64, rejects over 256 and supports count-only
  zero. `ConnectionAttemptWindow` / recovery default to 64 and reject over 128;
  pending attempts and subscribers each cap at 32. Render returned `ReAnchor`
  explicitly. File-only queries/actions refuse Network/Server/Unavailable routes;
  an unavailable destination retains its typed cause and remote intent.
- `FolderSearch` / Hotlist default to 50 and reject over 200; folder query text is
  at most 1,024 UTF-8 bytes. Completion rejects over 200 and reports incomplete
  coverage/generation. Recents retain at most 200 successful unique session visits;
  quick-key mappings retain at most nine IDs independent of the visible page.
  Search/open-picker does no provider probing. Remote targets use stable saved
  connection ID + relative folder, never a transient mount path. Management uses
  the exact reviewed store revision; favorite Undo is separate from file-job Undo.
- `View` / `QuickView` have required offset/length and mode-specific bounded
  payloads. `Commands`, `Connections`, Locations and saved/recent-search metadata
  are fixed/store-bounded collections rather than APIs with viewport paging; only
  their visible rows are rendered. The incumbent Connections retained cap is 1,024.
- Typed `Command::UpdateSettings` supports `wrap_f3`, `wrap_quick_view` and
  `maximized_f3` alongside `default_mode`, plus every listed settings group.
  Preserve desktop-specific values unless explicitly edited. A narrower registry
  adapter is not a missing typed API field or a reason to label them read-only.

## Target capture required in task 4

`UiMode::NamePrompt` currently keeps only `command_id`; `ConfirmDelete` keeps
`command_id`, display target and reason. Submission later re-resolves current
core context. Resize does not itself change that context, but watch/selection/tab
changes can make the original decision stale. Display text is not an action ID.

Rename already has `RenameArgs { name, index, generation, source_id, pane, tab,
entry_token }`. Core `rename_captured_job` resolves those fields and object token
together under the listing table lock. Task 4.1 must submit that captured identity,
preserve the name draft on typed refusal and never silently fall back to cursor.

For mkdir and destructive confirmation, capture the invoking pane/tab, file route,
directory/source and relevant generation/selection revision/cursor identity.
Validate the capture and dispatch the ordinary shared command in one
`ShellState::with_workspace_mut` lock hold. Do not restore old marks/cursor to force
an action and do not call row `select.context_prepare`: it can clear/replace marks
and move the cursor. Its `folder: true` form does preserve marks, but folder scope
alone does not validate a destructive chosen set.

Existing observations and typed stale refusals provide the starting contract, so
no new shared field is demonstrated as necessary in this docs task. Task 4 must
prove refusal with real watch/selection/resize regressions. The workspace lock is
not the listing worker's table lock: generation/token validation must not be
presented as atomic with row resolution merely because dispatch shares the outer
lock. Core's `chosen_paths` resolves selected IDs together within its enumeration
epoch, but its destructive arguments currently carry only confirmation. If a
forced slot-replacement interleave demonstrates unsafe retargeting, stop and
scope a shared validated-action delta with API/spec/CLI proof; do not substitute
private TUI operation policy. This is a required task-4 check, not a proven gap.

## Display limits and specification amendments

| Source limitation | Required truthful presentation / action |
| --- | --- |
| `PaneChromeSnapshot.capacity: None` has no detailed absence reason. | Show Unknown; show Offline only when typed route/availability says so. Do not invent a quota/provider error. |
| `CommandInfo` has no generic availability/frontend-support field. | Keep explicit terminal routing/support presentation and actual typed refusals. Help cannot infer support from registration or an assigned chord. |
| `JobConflict` lacks source size/mtime and destination mtime. | Show source path when present, target, existing size/kind. No invented timestamps or comparison metadata. |
| Directory `Row.size == 0` conflates uncomputed and known-empty. | Do not label zero as a proved recursive empty size. `SelectionSummary.unknown_size_count` supplies honest aggregate uncertainty. |

The coordinator's scoped `helm-tui` delta now replaces the following legacy
words in explicit MODIFIED requirements, preserving their scenarios. This is
contract reconciliation, not a claim that the terminal features are implemented:

1. **Search results remain bounded and core authoritative:** replace viewport
   `Query::Find` wording with `FindStatus` + nonzero viewport `FindResults`, retaining
   stale-generation refusal, hidden no-polling and unusable-geometry no-read rules.
2. **Search result navigation and actions preserve ownership:** replace absolute
   index action identity with session + stable hit. Keep bounded absolute position
   for paging; Enter dispatches `find.jump` for the captured session/hit and returns
   only after actual core landing. Preserve failed-action and pane-state scenarios.
3. **Alt+F7 hides and resumes while Escape cancels / Search presentation adapts:**
   resume through typed status/results without restart; cancellation is verified by
   `FindStatus` reporting `NoFindSession`; resize retains stable selected hit and
   result offset. Retain stop/partial/coverage and pane-local close-results behavior.
4. **The real TUI binary proves the search workflow:** fed results are a flat
   overlay; selection/sort/filter are no-ops there. Replace the loose “selection
   change” assertion with exact hit cursor/path effects and preservation/restoration
   of the living underlying directory. Keep fixture-specific jump/feed/cancel proof.
5. **The TUI manages saved connections through core commands:** reconcile selection
   by `ConnectionInfo.id`, not nickname; new create/update/rename/forget actions
   address stable IDs. Nicknames remain display/edit values and legacy adapters.
   Update Save/Delete scenario command names to the chosen stable-record paths.
   Connect/Open scenarios must name captured route/attempt identity and separate
   accepted connection, folder listing, save and keychain outcomes while retaining
   consent, TOFU, changed-key refusal, secret clearing and failed-open focus.

No stronger display promise above requires a new API for the approved design.
The delta also explicitly records the approved expanded Find handoff's complete
criteria, saved/recent drafts, refinement, preview and coverage presentation.
Independent group/final review and actual implementation evidence remain required
before these requirements can be synchronized or archived as delivered.

## Source and verification record

Checked typed enums/DTOs in `crates/helm-api/src/{lib,favorites,routes,catalogue}.rs`;
registered IDs/schemas in `crates/helm-core/src/command/{catalog,args}.rs`; dispatch
in `crates/helm-core/src/dispatch.rs`; target resolution in
`crates/helm-core/src/workspace/{commands,selection,tab}.rs` and `session.rs`;
viewer input/index conversion in `workspace/view.rs` and `viewer/session.rs`;
favorite limits in `workspace/{hotlist,folder_navigation}.rs`. Checked terminal
owners in `apps/helm-tui/src/{app,state,mode,queue,search,viewer,connections,
locations,palette,layout,window}.rs`, CLI grammar in `apps/helm-cli/src/lib.rs`,
and desktop's existing keymap recomposition in `apps/helm-desktop/src/state.rs`.
Read the affected delta and relevant main requirements in `helm-tui`,
`frontend-api`, `queue-ui`, `find-files`, `keymap-customization`,
`connection-attempts`, `remote-recovery`, `folder-navigation` and `hotlist-store`.

Executed `openspec status --change workspace-tui-redesign --json` and
`openspec validate workspace-tui-redesign --type change --json`: both exit 0;
planning readiness does not mean implementation completion. Existing Windows
`target/forge-windows-checks/debug/helm-cli.exe --help` and `workspace --help`
exit 0 and expose `query-api` / `command` and named workspace query paths.
An isolated live CLI workspace at `target/forge-temp/contract-map-20261008`
queried QueueSummary, count-only Active, Settings, live Help binding, folder
context/search, paged Hotlist, count-only catalogue/recovery and RestoreSnapshot:
exit 0, with empty bounded rows, typed defaults and captured pane/tab IDs.
The first invocation failed because the queue directory had not been created;
creating that exact fixture directory fixed setup. An initial top-level `query
--help` probe exited 1 because queries belong to `workspace`, not a standalone
subcommand. Neither is a product regression.

No TDD cycle applies: this task adds only this contract document; no production
code, runtime behavior, API schema or tests changed. CLI observations check the
existing entry point, not new redesign behavior; live PTY/cell and changed-domain
acceptance remain in their implementation tasks. No shared delta/CLI regression
test was added because no required absent contract was demonstrated. Task evidence,
checkboxes, commits and spec amendments remain coordinator-owned. Ultron tools
were unavailable in this implementer's tool set; source checks supplied this map.
