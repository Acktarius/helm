# TUI workspace redesign

Proposed September 8, 2026 at the user's request. Delivery order **9**, after
`workspace-favorites-navigation` (8b), transitively after Find (8a) and network recovery; [PLAN.md](PLAN.md) owns sequencing. The
[OpenSpec change](../../openspec/changes/workspace-tui-redesign/proposal.md)
and [tasks](../../openspec/changes/workspace-tui-redesign/tasks.md) track implementation.
Mode: **Operate** — keyboard-first file work in a local terminal or over SSH.

## Direction

Give filenames the most room, make the source pane unmistakable, and keep the
destination visible during file work. Inherit the desktop refresh's ink/slate
and Daylight surfaces, blue selected rows and brass cursor/focus accents.
Translate hierarchy into cells, aligned columns, weight and short labels;
desktop pixel sizes, shadows, icons and row-density settings do not map to a
terminal. One file occupies one terminal row.

The [interactive design preview](tui-preview.html) contains eight proposed
screens plus 80-column and 60-column workspace variants. Its controls switch
illustrative screens and themes; it is not a running file manager. Synthetic
paths, counts and progress are explicitly design fixtures. The proposal is
reviewable now; it does not claim visual approval or runtime acceptance.

## Current evidence

Source review: `apps/helm-tui/src/app.rs` (`draw_pane`, `format_row`, task
renderers), `layout.rs`, `theme.rs`, the `helm-tui` capability and
`docs/running-helm.md` §7. No current live TUI screenshot was supplied; the
incumbent assessment is based on these renderers and their buffer tests.
The approved Night desktop reference was inspected; its latest written
corrections still govern desktop work.

| Current presentation | Proposed change |
| --- | --- |
| Names followed immediately by size; no column header | Fixed metadata columns; filename gets remaining cells |
| Path embedded in a box border; active label at bottom | Active tab and pane identity at top, separate path line |
| Reversed cursor and a selected-file asterisk | Separate cursor and selection marker cells, plus independent row styling |
| Name and safety prompts compete with status-line hints | Bounded dialog with target, input/reason and fixed action footer |
| Full-screen task screens use different layouts | Shared title, content, local status and shortcut structure |
| Night RGB palette exists, other roles use named colors | Complete semantic Daylight/Night maps with portable fallback |

Keep the existing strengths: 80-column dual panes, bounded core queries,
terminal keymap, explicit unavailable states, persistent stores and real
terminal acceptance scripts. This is a composition and interaction redesign,
not just a palette update.

## Workspace geometry

Canonical design frame: **120 columns × 36 rows**. At normal height, each pane
uses a tab/identity row, a path row, a column-header row, its file viewport and
one summary footer. Use a single-cell divider between panes and thin horizontal
rules only where they separate tasks; avoid nested boxes around every region.
The global bottom two rows hold activity/Undo and live shortcuts. An idle
filter consumes no additional row; opening it adds one within its owning pane.

At 80×24 retain two panes and at least 15 file rows when the filter is closed
and operations use one band. Column choices depend on **each pane's** available
width: at 56+ cells show Name, Ext, Size and Modified; at 40–55 show Name and
Size; below 40 show Name with directory suffix and state markers. Hide Modified
then Ext then Size before taking useful filename space. Keep the full filename
including its extension, even when the Ext column is present; clip by display
cells with an ellipsis while preserving a useful suffix.

Below 80 columns show only the active pane, with `Left active` / `Right active`
and the other pane's short destination label. Tab swaps the visible pane,
preserving both panes' path, tabs, cursor, selection and filter. At short heights
collapse optional metadata, secondary operation rows and tabs into the path
identity before giving up on the existing 24×6 browse floor. Task screens have
their own measured minimums; below those show the required size and keep Escape
and quit reachable without issuing content queries.

Overflowing tabs keep the active tab visible, show an overflow count and remain
reachable through existing commands. Paths keep location/root and trailing
folder; full values remain inspectable. Footer priority is selected count/bytes,
item count, then capacity. Show capacity once per pane, with unknown/offline
text when unavailable. Never fetch full listings to compute chrome.

## State and terminal language

| Meaning | Terminal treatment |
| --- | --- |
| Active pane | Brass identity text plus explicit `active` label |
| Keyboard cursor | Dedicated `>` cell; brass marker on active pane, neutral marker on inactive pane |
| Selected file | Independent `*` cell plus blue row fill in explicit RGB themes |
| Cursor on selection | Both `>*` remain visible; selection fill survives focus changes |
| Directory / symlink | Blue name plus `/`; symlink indication retains textual meaning |
| Failure / attention / success | Red / amber / green plus a readable state word |
| Unknown progress | `Calculating` or the actual waiting stage; no invented percent or ETA |
| Input focus | Visible input caret and field indicator, distinct from selected choices |

Use the existing theme IDs: System, Dark, Daylight (`light`) and Night Helm.
System retains terminal-owned foreground/background. Explicit RGB themes derive
from the finalized desktop roles with tested conversions, including readable
metadata and selection foreground. Named ANSI colors and monochrome retain
meaning through the markers and words; terminal-controlled palettes cannot
promise fixed contrast ratios. Validate controlled palettes for readable text
and state contrast without applying DIM to already-muted essential text.

No Nerd Font, emoji, image protocol, mouse or terminal-specific key protocol is
required. Box drawing has an ASCII fallback. Clip UTF-8 by terminal cell width;
cover CJK, combining marks, emoji filenames and escaped control characters.
Rendering untrusted names must never emit terminal control sequences. Rows and
progress indicators remain still between actual state changes.

## Screen family and required behavior

The preview demonstrates the main composition of T01–T08. The variants below
are implementation acceptance work, not claims that every state is pictured.

| ID / surface | Composition and behavior | Required variants |
| --- | --- | --- |
| T01 Workspace | Compact tabs/path, aligned rows, separate markers, summary and contextual shortcut row | Both active sides; selected cursor; long names/tabs/paths; empty/loading/error/offline; 120×36, 80×24, 60×20, 24×6 |
| T02 Jobs and details | Full-screen Active/History list, selected job detail beside it when wide and stacked/second screen when narrow; stable job ID focus | Idle/one/two/many, paused, recovered, conflict, failed, completed with errors, unknown total; bounded file outcomes |
| T03 Dialogs | Centered task title, exact target/destination, body or input, local error, fixed actions; full available area when narrow | New folder/rename, trash/permanent subset, cancel job, conflict with source/destination facts; long reason scrolls |
| T04 Find | Name/Content/Root fields above bounded aligned results; stage/count separate from action footer | Empty, streaming, cancelled/failed, long hit paths; hide/resume, jump and feed; narrow form |
| T05 Viewer / quick view | File/mode title, bounded content, position line and local controls; quick view replaces inactive pane or narrow full area | Text/hex/image metadata, large files, open/read failure, search/no match/goto validation, exact pane restoration |
| T06 Locations / Network / Connections | Compact known-location picker; typed Network/server listing; saved list with detail and one connection editor | Empty/partial/error, saved/discovered/mounted distinction, protocol validation, sign-in/trust/changed-key refusal, OS handoff, stale/unavailable/retry/disconnect |
| T07 Settings | Full-screen four-section navigation, grouped fields, bounded live sample, local save status | Appearance/Keymap/Tools/General, System/Dark/Daylight/Night, search/no results, invalid edits, load/save failure |
| T08 Keyboard Help / Commands | Searchable live action names and terminal bindings; category/detail for help, execute for palette | Rebound/unassigned/unsupported, filter empty, long chords, errors, help-to-Keymap return; narrow layout |

One operation uses one activity row with its label and progress. Two may use
two rows at 28+ terminal rows; at shorter heights show the priority operation
and `+1 job`. Many use the priority operation and an unfinished count, with F2
opening Active. Keep attention visible and Undo truthful; History remains
separate. Details use the predecessors' actual current-file/path/rate/time
observations and state-valid controls; selection never silently retargets an
action when queue order changes.

Dialogs own input until dismissed; Escape cancels only the dialog, preserving
the underlying job when resolving a conflict. Keep the existing y/n safety
keys and conflict choices, default focus to a non-destructive action, and never
hide the permanent-delete subset in clipped text. Background updates must not
move focus or change the addressed job/connection. Small terminals use a
scrollable body with actions kept visible, not a truncated safety sentence.

Keep F2 Jobs, F3 View, F4 Edit, F5 Copy, F6 Move, F7 New folder, F8 Trash,
Alt+F7 Find, Ctrl+Q Quick view, Ctrl+F filter, Ctrl+P Commands and Ctrl+Z Undo
as resolved by the live terminal keymap. On narrow screens abbreviate or omit
lower-priority hints while Commands/Help retain every supported action. Global
`q` must not quit while typing a filename, search or secret. Escape and focus
return follow each existing task's contract, including find hide versus cancel.

Settings reuse shared typed loaders/commands and existing persistence. Terminal
Appearance previews terminal colors; desktop pixel density/icon settings are
identified as desktop-only and never change terminal row height. New terminal
bindings, if needed, must be explicit keymap data, conflict-checked and visible
in Help. Preserve other frontends' settings and keymap values on every save.

## Implementation boundaries

Ratatui and crossterm remain. Share small frame/field/list/action renderers
inside `helm-tui`; split touched drawing code from `app.rs` only as needed to
keep input ownership and layout readable. `layout.rs` computes final body
rectangles; those exact heights drive listing/search/viewer/queue windows.
Do not leave the existing fixed shell-row calculation behind after adding
tabs, footers or dialogs.

Orders 5–8 own operation observations, routes, attempts and recovery. Reconcile
order 8a's shared `find.close_results` command and stopped/query observations
as well: expose pane-local close through Commands without adopting the
desktop Escape-to-hide change; TUI Escape still cancels its find session.
Reconcile their synced specs before implementing this phase, especially queue deltas
that may supersede today's aggregate wording. Reuse these contracts; missing
shared fields require explicit spec/API/CLI work, not frontend guesses. All
existing actions remain reachable, including terminal-specific deviations.

Deferred: new providers, sixel/Kitty image rendering, required mouse gestures,
shell embedding and configurable terminal row density. These are separate
features, not prerequisites for equivalent visual and interaction quality.

## Acceptance and evidence

Extend existing Ratatui `TestBackend` tests to assert both cells **and styles**,
all cursor/selection combinations, column alignment, action visibility and
non-overlapping rectangles. Test every explicit theme, System, ANSI and a
colorless interpretation; exercise zero/tiny/resized geometry. Count queried
rows/bytes and invalidations to enforce bounded work; no wall-clock assertions.

Reuse the archived V2-c shell, search, viewer and connection PTY scripts
(PTY means a simulated terminal that drives the actual binary). Extend their
screen parsing only for emitted sequences and new layouts. Isolate queue,
settings, keymap, hotlist, connection and credential stores. Assert copied
bytes, job state, selected paths, restored panes, persisted edits and trust
refusals, not just labels. Any new shared behavior also needs a `helm-cli`
entry-point test. No unrequested soak runs.

Capture live T01–T08 and state variants under
`evidence/workspace-tui-redesign/`, with binary commit, terminal/cell geometry,
font, color capability, theme, fixture and key sequence. Compare terminal
regions and state meaning against this design; desktop PNG similarity is not
a terminal acceptance gate. Record actual e2e outcome and untested platform
limits. Extend the existing harness; if a required loop truly needs new
infrastructure, describe that gap and cost before adding it per AGENTS.md.

Planning e2e is `notApplicable`: this change adds design material and tasks.
Implementation tasks remain unchecked, and the proposal is not archived.

## Find capability handoff — September 9

Order 8a now includes the [expanded Find design](FIND.md#capability-upgrade--september-9-2026):
saved/recent criteria, multiple roots/exclusions, independent name/content rules,
date/type filters, skip coverage and bounded refinement/sort/preview. Consume the
synced typed model, hit identities and commands in order 9; do not recreate search
logic in the terminal. Extend T04 criteria and command access as needed after sync,
retaining TUI Escape-to-cancel. The current terminal preview does not demonstrate
these new controls and must not count as their acceptance evidence.

### What 8a delivered for order 9 — September 30, 2026

Order 8a is complete, synced and archived 2026-09-30 (ADR-0117, ADR-0118).
Reconcile order 9 against the synced specs. Order 9 consumes these
shared contracts; none needs a terminal-side reimplementation. Details:
[running-helm](../../docs/running-helm.md) § Find files.

- **Typed criteria.** `find.start` takes the typed fields (`scope`, `roots`, `name_mode`,
  `name_target`, `name_match_case`, `content_mode` including not-contains and regex,
  `content_match_case`, `content_whole_word`, `extension_groups`, `modified`, `hidden`,
  `exclude_files`, `exclude_folders`); a refused field fails `InvalidFindCriteria` naming it.
  `Query::FindExtensionGroups` lists the file-type groups.
- **Outcome and coverage.** `Query::FindStatus` (typed `outcome`: running / stopped /
  exhausted / failed; per-root state; `coverage.complete` and per-reason skip counters) and
  `Query::FindSkipped` (paged, typed reasons). Show Stopped, Complete and "some items skipped"
  from these; never infer completeness from a hit count.
- **Results by hit id.** `Query::FindResults` pages the refined view; `find.refine` (filter,
  sort, direction), `find.set_cursor` and `find.jump {session, hit}` address hits by stable id
  (a replaced session is `StaleFindSession`). `Query::FindPreview` gives one hit's text context.
- **Saved and recent searches.** `Query::SavedSearches` / `SavedSearch`, `RecentSearches` /
  `RecentSearch` and `find.saved.{save,rename,delete}`, `find.recent.clear`. Loading only fills
  criteria. Recent history is off by default (`[find] record_recent_searches`); `HELM_SAVED_SEARCHES_FILE`
  isolates the store in tests.
- **Close results.** `find.close_results {tab?}` returns a tab showing find results to its own
  folder and keeps the search. Catalogued as **Close Find Results**, no default chord: reach it
  through Commands. A tab not showing results is a no-op; an unknown tab is `UnknownTab`.

**Already in `helm-tui`:** the full-screen Find workspace (Name / Content / Root, Results
cursor by hit id via `find.set_cursor`, Enter jump by hit, `f` feed), the Filter field (Tab from
Results) with live `find.refine`, `s` / `S` sort cycle and reverse, "N of M hits", and
Alt+F7 hide/resume. Not yet in the terminal: the Advanced and Saved surfaces, recent history,
F3-style preview, skipped-coverage notes and Close Find Results through Commands.

**Escape stays cancel.** The desktop change (Escape, Close, X and a repeated Alt+F7 hide the
dialog; statusbar Reopen/Stop; **Discard search**) is desktop-only. In the TUI Escape still
cancels the core session and returns to the panes, and Alt+F7 remains the hide/resume key.
The terminal preview does not depict the new controls and is not their acceptance evidence.

## Favorites handoff — September 10, 2026

Order 9 now follows [workspace-favorites-navigation](../../openspec/changes/archive/2026-10-07-workspace-favorites-navigation/proposal.md)
(8b), transitively after Find (8a). [FAVORITES.md](FAVORITES.md) supplies the shared
folder-navigation behavior; the terminal consumes its final core/API contracts.
Add a search-first Ctrl+D picker with source filters, explicit pane/tab actions,
full-target inspection, stable quick keys and preserved source selection for
other-pane navigation. Add separate revision-aware favorites management with
Save/Cancel, group/reorder/remove/Undo and shared remote/store recovery.

The existing TUI change's tasks 6.6–6.8 and added `helm-tui` requirements own this
presentation and real-terminal acceptance. Use terminal-safe bindings and bounded
queries; do not build another store or ranking algorithm. Extend preview/state
coverage and terminal captures before claiming these views delivered; existing
T01–T08 studies do not yet depict the new favorites screens.

### Shared contracts archived for order 9 — October 7, 2026

The 8b implementation uses API crate 0.2.0, a deliberately breaking Hotlist
window/record change; rebuild bundled consumers together. Favorites is completed,
synced and archived with delegated production composition acceptance and final
independent review (ADR-0119, ADR-0120). Terminal presentation remains order 9.

- `Query::Hotlist` pages raw saved order and legacy aliases; `Favorite` reads one
  stable ID. `FolderSearch` ranks the full cached collection before returning at
  most 200 rows (50 default), typed availability, source/tab identities, fixed
  quick-key IDs and shared picker-scoped action bindings. Do not duplicate ranking.
- `FolderContext` captures source/opposite pane, tab and route generations.
  `folders.open` shares current/new/other/other-new/exact-switch guards. Observe
  `FolderOpen` by intent, distinguish acceptance from eventual listing, and
  cancel only that intent. Pick-only `folders.resolve` changes no workspace state.
- `folders.complete` is asynchronous local-only work with bounded scan/rows and
  eight pending workers; obsolete generations cannot publish and cancelled
  workers keep their permits until I/O exits. Recents are 200 session visits;
  `navigation.record_recent_folders` and `folders.recent_clear` do not alter history.
- Favorites v2 keeps exact local components or a saved connection ID plus relative
  folder, never a transient mount. Save an unsaved connection first through the
  shared coordinator; retain partial-save drafts and repair forgotten IDs.
- Metadata management returns revision/record ID/changed/Undo acknowledgements.
  Require the reviewed revision for edit/remove/reorder/groups/Undo. Keep dirty
  drafts on conflict; refresh explicitly without overwriting a malformed store.
  Group drafts must retain their own observed revision even when parent metadata
  refreshes. Copied SFTP/SMB addresses are encoded for exact typed-target
  roundtrip; Open tabs retains that resolved display and distinct switch IDs.

The existing TUI stub now consumes bounded records truthfully; it does not claim
the redesigned picker/manager. [Storage](../../docs/favorites-store.md),
[CLI grammar](../../docs/running-helm.md) and
[8b evidence](evidence/workspace-favorites-navigation/) are the handoff references.
