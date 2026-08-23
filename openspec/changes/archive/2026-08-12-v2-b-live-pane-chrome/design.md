## Context

The first V2-b change completed row modifiers, opaque-tab activation, and the pane splitter. The desktop now has an active-context seam, but pane chrome still depends on the broad Workspace snapshot and renders neither typed path/provider context nor interactive core sort/filter state. `ListWindow` already carries bounded rows, active-view total, generation, enumeration phase, and listing error; locations and saved SFTP connections are separately queryable; `view.sort`, `nav.quick_filter`, `SetFilter`, `Navigate`, and tab activation already own mutations.

This change crosses VFS identity, workspace/API DTOs, registry/keymap, CLI, SolidJS, and real WebKit. P1 requires bounded windows and forbids an extra count scan; P2 requires shared surfaces to remain headlessly observable. Existing `VPathRepr` display/round-trip limitations are accepted.

## Goals / Non-Goals

**Goals:**

- Render live, accessible sort, breadcrumb/provider, location, listing-state, and quick-filter chrome for each pane.
- Keep paths, provider identity, sort/filter state, counts, and navigation semantics in Rust.
- Make one workspace-wide desktop `CoreCommandGateway` the mandatory, exclusive dispatch entry for every product core `Command` and registered `Execute`, so context changers cannot redirect addressed actions.
- Report only deterministic cached availability facts and prove domain effects through the actual CLI binary and a dedicated real-WebKit fixture.

**Non-Goals:**

- Function bar, context help/menu, drag and drop, or the rest of V2-b discoverability.
- New tab-addressed mutation commands, a second listing lifecycle, or an unbounded listing/count query.
- Network reachability probes, timers, status events/subsystems, or calling unknown network/connection state offline.
- Redesigning path bytes/display, deterministic slow-provider WebKit infrastructure, or frontend provider/path inference.

## Decisions

### 1. Add a bounded tab-addressed chrome projection

Add `Query::PaneChrome { tab } -> QueryResult::PaneChrome(PaneChromeSnapshot)`. The snapshot contains the logical full path; cumulative breadcrumb items with display labels and typed `VPathRepr` navigation targets; a typed API provider identity and label; core sort key/direction; and committed filter. It deliberately contains no total or rows. Its size is bounded by path depth and constant metadata, never directory size. Workspace stays focused on pane/tab structure, and row lifecycle/count stays in `ListWindow`/`WindowResult`.

The panel renders the match count only from the exact `WindowResult` whose bounded rows and lifecycle it displays. It never combines a chrome query total with a separately fetched window and performs no extra count scan. This is preferable to adding fields to every Workspace tab or assembling crumbs/provider identity in TypeScript.

### 2. Provider identity is explicitly layered

`helm_vfs::ProviderKind` is `#[non_exhaustive]` with `Unknown`, `Local`, `Sftp`, `Archive`, and `Virtual`. Add a default `VfsProvider::kind()` returning `Unknown`; production Local/SFTP/archive providers and Fake override it, with Fake returning `Virtual`. MountTable resolves the serving provider's base kind by longest segment prefix.

`helm_api::ProviderKind` is the transport enum with the snapshot-guarded existing serde spellings `Unknown`, `System`, `Local`, `Network`, `Sftp`, `Archive`, and `Virtual`. It is deliberately exhaustive and versioned by the API schema: `Unknown` represents an existing provider whose kind is unclassified, not permission for arbitrary future JSON variants. `helm-core` owns an explicit conversion from every VFS variant and the stable fallback-label mapping. Only after VFS reports `Local` may core refine it to `System`, `Local`, or `Network` from the longest matching typed Location root. Tests cover all variants, wire spellings, Fake-to-Virtual, refinements, and fallback labels.

Breadcrumbs are built in core from the tab's logical `VPath`; each item carries a cumulative target, including a root target. Lossy labels are presentation only and targets preserve the existing `VPathRepr` contract. No frontend root detection or slash parsing is allowed.

### 3. Availability and action state remain separate axes

`LocationAvailability::{Available, Unavailable, Unknown}` describes only known current reachability/availability. It is projected purely from cached drive classification, mounted-location ids, and the saved connection's existing `connected` field. System/local and mounted SFTP are `Available`; an unprobed OS network location is `Unknown`; connected SFTP is `Available`; disconnected SFTP is `Unknown`, never `Unavailable`. `Unavailable` is reserved for a deterministic cached unavailability fact, although the current no-probe projection need not emit it.

The projection is a pure function whose signature accepts only cached classification/mounted ids/`connected`; it receives no provider, probe, timer, or event handle. A focused unit test makes that boundary mechanical. Saved connections retain `connected` and gain the same computed `location_id` as mounted Locations. Desktop separately renders deterministic connected/disconnected action state, deduplicates by `location_id`, prefers a mounted Location, and selects open/connect behavior from mounted/connected state rather than availability. `Unknown` is never labelled offline.

### 4. Core commands remain semantic owners

Headers dispatch registered `view.sort { key }`; core retains same-key direction toggling. The visible headers are Name, Size, and Modified. If core sort is Extension, Name visibly carries the Extension sort label and direction. Breadcrumbs dispatch typed targets through `Command::Navigate`.

The quick-filter input keeps only an ephemeral draft. Live changes dispatch typed `Command::SetFilter`; successful refetches replace committed filter from `PaneChrome` and render `N matches` from the same `WindowResult` as the rows. Escape clears through core, refetches, then returns focus to the row scroller. There is no denominator or extra scan.

### 5. Ctrl+F opens editing; it does not apply an empty filter

Register core-owned no-op `ui.quick_filter_open`, bind Ctrl+F to it, and have desktop focus the active pane's search input after successful dispatch. Keep `nav.quick_filter {pattern}` functional and enumerable for CLI/headless callers, but remove its default chord.

Global keyboard routing ignores editable targets except the quick-filter's explicit Escape handling. The existing virtualized list/listbox semantics remain unchanged. Each pane uses a native sort-button group labelled for that pane; every button has `aria-pressed`, an accessible label naming its sort key and current direction, and a visible direction indicator. No `aria-sort` is used. Breadcrumbs are labelled `nav` landmarks with the current crumb carrying `aria-current="location"`; search inputs have pane-specific accessible labels. Each pane has exactly one polite match/status live region that suppresses unchanged duplicate announcements, while failure uses an alert. Native focus and real-WebKit attribute/focus assertions guard the structure.

### 6. One workspace-wide CoreCommandGateway owns every product command dispatch

Desktop defines exactly one workspace-scoped `CoreCommandGateway`. It is the mandatory entry for **every** product core `Command` and registered `Command::Execute` dispatch, not only active-context mutations. A structural import/call-site guard permits only the gateway's bridge adapter to reach the low-level bridge command-dispatch function; components, controllers, keyboard/palette helpers, overlays, locations/history helpers, and autoruns may query outside the gateway but cannot dispatch. Read-only core queries and non-command shell bridge calls may remain outside this exclusion domain, but they cannot dispatch a product command. Settings/keymap writes and every other generated API `Command` variant are product commands and must use the gateway.

The implementation inventories and routes all current desktop command sites: keyboard resolution and confirmed follow-ups; tab-strip activate and close (including active-tab replacement); pane switching and row pointer/double-click plans; command palette; location, navigation/history, hotlist, viewer, find, multi-rename, connections, settings/keymap/appearance, and intro overlay actions; queue/job submission; shipped `e2e-testing` autoruns; and the new header, breadcrumb, and filter chrome. The inventory classifies each command as a one-off dispatch or an addressed chrome action and is checked by a structural test so a new direct bridge import/call fails review or CI.

Every one-off core command takes one exclusive gateway queue unit, including standalone `tab.activate`, `tab.close`, `panel.switch`, location/navigation/overlay commands, and keyboard/palette dispatch. An addressed chrome intent takes one indivisible exclusive unit spanning: activate the addressed opaque tab, await and confirm the activation refresh, check cancellation, dispatch the active-context mutation, and refetch both chrome and window. Nothing—not even a standalone context changer—may interleave within that unit. No addressed core mutation is added.

Per-pane latest-intent tokens remain only for coalescing and rejecting stale presentation. They do not provide mutation safety. Before mutation, an obsolete intent is cancelled; this remains required for rapid same-tab filter input. Refetch completion also checks the pane token/tab before presentation.

Adversarial gateway tests overlap atomic header and filter actions with standalone representatives from every inventoried context-changing class: `tab.activate`; `tab.close` where replacement changes the active tab; `panel.switch`; location/navigation/overlay actions; and keyboard/palette context changers. The classification is exhaustive, with a representative overlap for each class. Each test asserts the final core state of both involved tabs and the complete gateway dispatch trace, proving no command appears between activation/confirmation and mutation/refetch. Separate coverage proves a superseded same-tab filter is cancelled before mutation and never reaches core.

### 7. Chrome is modular and rows remain bounded and still

Place the sort group, breadcrumb/provider, location strip, quick filter, and listing presentation under the panel boundary while retaining the current virtual `ListWindow` scroller and list/listbox semantics. A shared CSS column contract aligns Name/Size/Modified controls and rows. Container queries react to each pane's width, role-named tokens supply colors, and no transition/animation is applied to rows.

Pure state tests define lifecycle precedence from one `WindowResult`: Failed (including `listing_error`) is loud and wins; Slow is visibly slow; incomplete Streaming is visible with or without landed rows; Complete chooses ready/empty. Real WebKit does not fake deterministic slow/failure timing.

### 8. Product evidence uses pinned CLI grammar and the exact desktop binary

Under `helm-cli workspace --root ...`, add script directives `query pane-chrome <left|right>` (the CLI resolves that pane's opaque active tab internally) and `query connections`, alongside existing `query window` and `query locations`. Binary-spawning integration tests run the actual CLI and use fresh post-mutation `pane-chrome` and `window` queries to prove provider/path/sort/committed filter, plus `WindowResult` total/rows and availability/shared identity. Core tests separately query an arbitrary background opaque tab. Every exhaustive `Query`/`QueryResult` consumer is traced and updated, including `helm-tui`, the desktop bridge, and generated TypeScript.

The dedicated real-WebKit fixture proves fixture-derived header toggles/row order, nested navigation and breadcrumb return, Ctrl+F live filtering/count, Escape clear/focus return, and opening a local Location. It uses sequential production UI/plugin calls, no direct bridge/core access, and fails closed on placeholders. `e2e.json` runs actual CLI binary integration coverage, then builds frontend assets and the release desktop with `--features e2e-testing`, and drives that exact binary.

## Risks / Trade-offs

- **[Risk] A standalone context changer redirects an addressed command.** → The one workspace-wide `CoreCommandGateway` exclusively owns every product command dispatch; exhaustive-class overlap tests assert both tabs’ core state and the dispatch trace.
- **[Risk] Rapid filter drafts mutate after supersession.** → Check the pane's latest-intent token inside the atomic gateway unit immediately before mutation.
- **[Risk] Provider labels drift from mount ownership.** → Resolve the VFS base kind from MountTable longest-prefix ownership and refine Local only from typed longest-matching Locations.
- **[Risk] Location lists duplicate a connected SFTP entry.** → Share deterministic `location_id`, deduplicate, prefer mounted items, and derive actions from mounted/connected rather than availability.
- **[Trade-off] Network and disconnected connections show Unknown availability.** → Honest bounded state is preferable to inferred reachability.
- **[Trade-off] Extension has no dedicated column.** → Represent it explicitly on Name until a later column model is justified.

## Migration Plan

1. Land additive layered VFS/core/API types, provider overrides, pure availability projection, query dispatch, snapshots, exhaustive consumers, generated TypeScript, and actual-CLI acceptance.
2. Land registry/keymap changes, the single workspace-wide `CoreCommandGateway`, its complete dispatch-site migration/guard, and pure listing/filter/race controllers.
3. Add accessible panel components and responsive styles, then the dedicated real-WebKit fixture/spec.
4. Update ordinary docs/consumers, complete verification, and commit coherent implementation/spec/docs work without pushing.
5. Only after verification and those commit(s), run `openspec archive v2-b-live-pane-chrome --yes`; let archive merge deltas into canonical specs (no manual canonical copying), strictly validate the archived result, perform the archive-to-ADR decision/stamp, and commit the archive separately as `openspec: archive v2-b-live-pane-chrome` without pushing.
6. Rollback removes the additive query/fields and UI callers together; there is no persisted-data migration or network subsystem to unwind.

## Open Questions

None. The remediation decisions fully select the behavior above.
