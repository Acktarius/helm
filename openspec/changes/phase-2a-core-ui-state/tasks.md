## 1. Platform drive enumeration

- [x] 1.1 Define the portable drive-enumeration trait in `helm-platform` (mount root, display label, volume kind) with a typed error, plus unit tests for the error path
- [x] 1.2 Implement the Unix enumerator (root mount, plus mounted volumes where cheaply discoverable) behind `#[cfg(target_os)]` inside `helm-platform` only
- [x] 1.3 Implement the Windows enumerator, probing drive roots once rather than per call
- [x] 1.4 Add the enumeration cache with an explicit refresh; test that repeated reads probe once and that refresh observes a changed drive set
- [x] 1.5 Test that a single unreadable mount degrades to a typed error without discarding successfully enumerated entries
- [x] 1.6 Verify `helm-platform` meets its ≥80% coverage floor on real code

## 2. MountTable delegation

- [x] 2.1 Change `MountTable::platform_local()` to build its mount set from `helm-platform` enumeration instead of probing
- [x] 2.2 Add a regression test proving repeated resolution performs no per-call filesystem probing of drive roots
- [x] 2.3 Remove the superseded probing TODO in `crates/helm-vfs/src/mount.rs` and confirm existing `MountTable` prefix-resolution tests stay green

## 3. Command registry

- [x] 3.1 Add the `command` module to `helm-core`: registry type, command metadata (id, title, category, default binding), and typed argument schema registration
- [x] 3.2 Implement dispatch by id with argument validation against the registered schema; test unknown id and wrong-typed argument both return typed errors without side effects
- [x] 3.3 Implement registry enumeration reporting each command's id, title, category, and currently resolving binding
- [x] 3.4 Implement fuzzy matching over titles and ids with ranked results; test subsequence matching and that a non-matching query returns empty rather than erroring
- [x] 3.5 Register the Phase-2A navigation commands (pane switch, enter, parent, root, refresh, swap, open-in-other-pane, new tab, close tab, history back/forward, hotlist, quick filter, palette entry point) as metadata with unimplemented handlers wired in group 5
- [x] 3.6 Add a test asserting no file-operation command (copy, move, delete, mkdir) is registered in this phase

## 4. Keymap layer

- [x] 4.1 Define the TOML keymap format and loader in `helm-core`; test that malformed chords and bindings to unregistered command ids both fail loading with actionable typed errors
- [x] 4.2 Implement chord parsing for modifiers and named keys, with property tests for parse/display round-tripping
- [x] 4.3 Implement chord resolution including multi-key prefix chords: pending-prefix state, completion, and unbound chords resolving to nothing without error
- [x] 4.4 Implement variant layering over a base map; test that a variant both adds an alternate chord and overrides a base binding
- [x] 4.5 Author the shipped Total Commander default keymap covering this phase's navigation and selection commands plus the documented `Ctrl+F` and `Ctrl+P` deviations
- [x] 4.6 Add the default-binding snapshot test; verify it fails on an unannounced binding change and passes when updated deliberately

## 5. Workspace, panes, tabs, navigation

- [x] 5.1 Add the `workspace` module: two pane columns, per-column tab strips with an active tab, and a workspace active side; test that column state is independent
- [x] 5.2 Implement the tab type owning a `ListingSession`, cursor, selection set, and history
- [x] 5.3 Implement navigation replacing the tab's `ListingSession`; test that a failed navigation leaves the tab on its original path with its prior contents
- [x] 5.4 Wire the navigation command handlers (enter, parent, root, refresh, swap, open-in-other-pane), including parent-at-root as a no-op
- [x] 5.5 Implement per-tab back/forward history; test that back returns to the previous directory and that a new navigation clears the forward stack
- [x] 5.6 Implement tab lifecycle: new tab inherits the active tab's path and becomes active; closing the last tab in a column returns a typed error
- [x] 5.7 Implement the cursor as a stable `EntryId`; test it survives a re-sort and reports absent when filtered out
- [x] 5.8 Implement the workspace event bus pumping each tab's session receiver and republishing pane/tab-tagged events; test two tabs deliver independently
- [x] 5.9 Implement the in-memory hotlist with add and navigate commands
- [x] 5.10 Wire quick filter and sort commands through the registry to the tab's existing `ListingSession` setters

## 6. Selection model

- [x] 6.1 Add the `selection` module storing selection as a set of stable `EntryId`s; property-test that selection operations compose
- [x] 6.2 Test that selection survives re-sort and filtering, including that filtered-out selected entries reappear when the filter clears
- [x] 6.3 Implement selection reset on navigate and on `Rescan`; test both clear selection and cursor
- [x] 6.4 Implement `Insert` (toggle then advance), including the no-overrun case at the final view row
- [x] 6.5 Implement pattern select, pattern deselect, invert, and select-all, each scoped to the active view; test that a filtered-out entry is unaffected
- [x] 6.6 Implement `Space`: toggle, plus recursive directory-size computation as a cancellable background job reporting through the event bus
- [x] 6.7 Test that directory-size computation returns immediately, reports asynchronously, and is cancelled when its tab navigates away

## 7. helm-api v2

- [x] 7.1 Add opaque `PaneId` and `TabId` types and re-address `Query::ListWindow` by tab (**BREAKING**) — resolved as `helm_api::PaneSide` (moved from `helm-core`) + new `helm_api::TabId`, re-exported by `helm-core`, not a second parallel type
- [x] 7.2 Add `selected` to `Row` and `cursor_index` to `WindowResult`; make the listing table emit selection-neutral defaults and the session layer decorate windows
- [x] 7.3 Add `Command::Execute { id, args }` and implement `Command::Navigate`, replacing its `Unsupported` error and updating the test that pinned it
- [x] 7.4 Add `Query::Workspace` (pane/tab structure with per-tab path, sort, filter, counts) and `Query::Commands` (registry with bindings)
- [x] 7.5 Add serde/schemars `ApiError` with conversions from `CoreError`; test round-trip equality and that a failing command surfaces an actionable error
- [x] 7.6 Tag events with their originating pane and tab
- [x] 7.7 Add a test asserting the public API surface is plain serializable data — no handles, pointers, shared memory, or callbacks (risk R8 / ADR-0004)
- [x] 7.8 Add a test proving a consumer that misses an event recovers current state by re-querying
- [x] 7.9 Update the `helm-api` schema snapshot to v2 in this change and confirm the guard fails on unreviewed drift

## 8. helm-cli wiring

- [ ] 8.1 Add workspace subcommands opening a workspace and navigating panes and tabs, printing the resulting window
- [ ] 8.2 Add tab subcommands proving two tabs on different paths list independently, and history navigation
- [ ] 8.3 Add selection subcommands (toggle, pattern select/deselect, invert, select all) reporting the resulting selection
- [ ] 8.4 Add a chord-resolution subcommand printing the resolved command id, and reporting unbound chords without failing
- [ ] 8.5 Add a registry-listing subcommand with fuzzy query, printing ids and current bindings
- [ ] 8.6 Assert domain side effects (paths, window contents, selection sets, resolved ids) in CLI tests rather than printed strings

## 9. CI and integrity

- [ ] 9.1 Add the command-registry snapshot gate (ids, argument schemas, default bindings) to CI
- [ ] 9.2 Verify the gate fails on a removed command and on a changed default binding, and passes when the snapshot is updated in the same change
- [ ] 9.3 Run the full workspace suite, clippy with `-D warnings`, and `cargo fmt --check`; confirm coverage floors hold for `helm-core` and `helm-platform`
- [ ] 9.4 Re-check the benchmark budget gate still passes after the listing-engine row-shape change

## 10. Product loop acceptance

- [ ] 10.1 Author the executable `e2e.json` steps driving the workspace end-to-end through the release `helm-cli` binary: navigate, open a second tab, select by pattern, re-sort and confirm selection survives, resolve a TC chord, and list the registry
- [ ] 10.2 Run `forge e2e run` and confirm it is green — this is the change's product-loop gate and must pass before verify
