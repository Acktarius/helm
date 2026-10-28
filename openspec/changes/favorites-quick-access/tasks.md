## 1. Reconcile foundations and add failing regressions

- [x] 1.1 Confirm that `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (order 9) are completed and synced into `openspec/specs/`, then reconcile their final contracts:
  - folder-query result identity, the slot domain, and group and record order;
  - the picker's sectioned All order, the per-pane entrance markup, and the manager fields;
  - picker-scoped mode bindings, the TUI menu and help primitives, and the API version mechanism;
  - whether `favorites-as-destinations` (F1) already shipped a drop spring-open menu that must share the quick-menu view.

  Verify by recording each name or order difference, and how it was resolved, in `design/workspace-refresh/evidence/favorites-quick-access/README.md`.
- [x] 1.2 Freeze the exact names of `hotlist.quick_menu`, the quick-menu and binding-preview queries, `RebindKey.args`, `CommandInfo.binding_details`, the pane-chrome saved-folder field and the binding-safe catalog metadata. Verify with reviewed failing diffs in the catalog and API schema snapshots.
- [x] 1.3 Add three regressions and confirm each fails on the reconciled baseline:
  - the desktop resolver opens the picker for `hotlist.go` with `{ id }`;
  - `Toolbar.keyCapFor` shows a lexicographically earlier favorite chord instead of `Ctrl+D`;
  - `RebindKey` cannot persist `hotlist.go` with an ID.

## 2. Core quick-menu view and saved-folder index

- [x] 2.1 Test, then implement, the quick-menu view. Verify with core unit tests covering:
  - Ungrouped-then-groups saved order, and the flattened cap of 12 with omitted and total counts;
  - Recent capped at 5, deduplicated against displayed favorites and excluding the captured tab's current folder;
  - Recent absent when `navigation.record_recent_folders` is false;
  - the Suggested slot absent without a source, and dedupe priority favorites, then recent, then suggested;
  - an unchanged ordering after recorded visits.
- [x] 2.2 Add the complete slot map, including slotted favorites beyond the cap, with typed stale-target and `NoWorkspace` results. Verify with tests that:
  - digits resolve to fixed IDs across reorder and filter;
  - with 1,000 favorites, including disconnected remotes, provider, metadata and connection call counters stay at zero;
  - reply sizes are no larger than 12, 5 and 5 rows.
- [x] 2.3 Implement the per-revision typed-target index and the pane-chrome saved-folder state: none, saved (first ID, label, group and further count) or unavailable. Invalidate it through the existing pane events. Verify with tests covering local and remote durable matches, virtual and find-result routes, case-sensitive providers, external store refresh without per-query reads, and a failed store reporting unavailable.

## 3. Core keymap: binding-safe arguments, missing targets, preview and listing

- [x] 3.1 Add binding-safe argument metadata to the catalog, with `hotlist.go` allowing exactly `{ id }`. Verify with catalog snapshot and registry tests that refuse `name`, paths, modes and pane or tab IDs, and that leave every other command's argument-free rule unchanged.
- [x] 3.2 Extend `RebindKey` with optional `args`, validated against the binding-safe shape. Enforce the rebind-time favorite-existence check and the modifier-or-function-key chord guardrail. Verify with keymap-customization tests covering the `keymap.toml` round trip across a fresh load, unknown-ID and unavailable-store refusals that leave the file unchanged, reset restoring the lower layer, unbind, and old argument-free requests behaving as before.

  Implement the existing Ctrl/Alt/Meta guard through the shared chord grammar/display and existing desktop/TUI adapters; preserve non-Meta canonical strings, argument-free sequences and default maps; add failing core/adapter regressions and report terminal Meta delivery limits without new input infrastructure.
- [x] 3.3 Route a chord-dispatched `hotlist.go { id }` to the active pane's active tab, resolved once at dispatch. Verify with dispatch tests covering:
  - navigation to the target;
  - a typed favorite-not-found error that names the chord, with no navigation, picker or lower-layer command;
  - needs-repair entering 8b's repair flow;
  - Undo of the removal reconnecting the chord.
- [x] 3.4 Implement the read-only binding preview over the desktop composition (default → preset → user) and the terminal composition (default → preset → terminal → user). It reports prefix shadowing, overlap with picker-scoped Alt+1…9, and a hook for the per-host OS-intercepted table. Also add the displaced-with-arguments details to `KeymapRebound`. Verify with tests showing Ctrl+F displacing quick filter in both compositions, F2 displacing the terminal queue panel only, Alt+2 overlapping another favorite's slot, and the preview leaving the overrides file byte-identical.
- [x] 3.5 Add `binding_details` to `Query::Commands`: arguments plus a favorite target of label and ID, missing, needs-repair or unavailable. Add bound chords to favorite records and quick-menu rows, and flag hand-edited bindings with unsupported arguments. Verify with tests on the Ctrl+D and favorite-chord listing, a store failure yielding unavailable, and an unchanged `bindings` chord list.

## 4. API and helm-cli product loop

- [ ] 4.1 Update the `helm-api` types, the version and compatibility narrative, the schema and insta snapshots, and the generated desktop TypeScript. Verify with a deliberate snapshot review and a deserialization test for old `RebindKey` JSON without `args`.
- [ ] 4.2 Add the CLI surface:
  - workspace `query favorites-quick-menu <left|right>`;
  - the saved-folder field in `query pane-chrome`;
  - `keymap set <chord> <command> --args <JSON>` and `keymap preview <chord> <command> [--args]`;
  - argument and target columns in `keymap list` and `commands list`.

  Verify with CLI unit tests for grammar, typed refusals and output records.
- [ ] 4.3 Run a fresh-process CLI product loop against an isolated store and keymap. It seeds grouped favorites and recents, queries the quick menu, navigates and reads pane chrome, sets and previews a favorite binding, and resolves and executes it in a workspace session. It then removes the favorite and lists the binding as missing, undoes the removal and executes again, and finally resets the chord. Verify by asserting the domain state: rows and counts, destination listing, overrides content and resolution results. Printed success alone does not count.

## 5. Desktop: split button, quick menu, entrance state, Help, Settings and manager

- [ ] 5.1 Implement the Favorites split button. The body keeps `toolbar-hotlist-go` and `hotlist.go`; the chevron gets `toolbar-hotlist-quick-menu` and menu-button ARIA. Split the padding as 8/2 and 2/8 px so the rest-state geometry is unchanged. Give each half its own hover, focus and expanded state. Use a chevron class that the 24rem stage does not hide. Verify with updates to:
  - `toolbarWidthAdaptation.source.test.ts`: the split-button term, a narrowest-stage floor of 287px or less against 384px, and the labelled tag count;
  - the `shellFocusOrder` source test, with the body before the chevron;
  - the `toolbar:chevron` note in `foundationCompare.ts`.
- [ ] 5.2 Make picker routing argument-aware in `overlays/hotlist.ts` and `keys/resolver.ts`. Take picker key hints from argument-free chords in the toolbar, palette and pane entrance. Verify that the task 1.3 regressions now pass, and that `Ctrl+D` still opens the picker.
- [ ] 5.3 Build the quick-menu overlay from the core view:
  - `role="menu"`, section groups and separators, and `aria-keyshortcuts` for digits;
  - Arrow/Home/End/Enter/Space navigation, digit activation beyond the cap, and non-activating letter type-ahead that skips digits;
  - Escape and Tab behavior, and outside-press dismissal with no background activation;
  - chord suppression while open, a snapshot that does not re-render under the pointer, and inline stale errors;
  - More… opening the picker for the same capture;
  - empty and unavailable states, clamped between 16 and 28rem.

  Verify with unit and DOM tests.
- [ ] 5.4 Add native acceptance on the existing harness, with Windows WebView2 in development and Linux WebKitGTK Playwright in CI. It covers opening by mouse and keyboard, a two-click navigation asserting the destination listing, a digit beyond the cap, More…, Escape focus return, the narrowest stage, and no chord leakage. Separately, audit the OS-intercepted chords on each host and record the tables that feed the preview warnings. Verify with passing specs and the recorded audit.
- [ ] 5.5 Render the saved-folder state in 8b's per-pane entrance: filled star plus the label at 12rem, and only the star below the 30rem container threshold. Add the accessible-name suffix and the tooltip with up to 3 further labels. Verify with source tests and a native test showing that clicking a saved folder's entrance opens the picker for that pane, with its normal selection, and leaves the store revision unchanged.
- [ ] 5.6 Add favorite-chord rows to Keyboard Help (8 inline, the rest under Details, search by label) and to the Settings Keymap section (target state, Remove shortcut, Change). Add the manager's Keyboard shortcut field: capture, preview confirmation, immediate persistence independent of the draft, disabled for unsaved favorites, and chords named in removal feedback. Verify with unit tests and a native round trip showing a displacement warning before confirmation and Help listing `Alt+Shift+H → Helm`.
- [ ] 5.7 Capture the toolbar at rest and verify it matches the pre-change toolbar in Daylight and Night. Also capture the hover, focus and expanded halves, the 52rem and 24rem stages, 1280×800 and 1024×768, 25/50/75 splits, enlarged UI, high DPI and reduced motion. Include the entrance in its saved and narrow states and the quick menu in its empty, large and unavailable states. Record the interaction-state note for VISUAL-CONTRACT.md and obtain user visual acceptance before creating any golden.

## 6. TUI consumers (on order 9's presentation)

- [ ] 6.1 Open the quick menu from `hotlist.quick_menu` via Ctrl+P or a user binding, anchored at the active pane header and built from the core view with order 9's menu conventions. Verify with a PTY test in which a digit opens a slotted favorite and the real listing is asserted, a resize that keeps focus identity, and a parity check against the CLI quick-menu output for the same store.
- [ ] 6.2 Add the header saved-folder marker with order 9's glyph fallback and truncation. Dispatch favorite chords without opening the picker. Show favorite chords in terminal help, with missing, unavailable and terminal-displaced states. Verify with cell snapshots at 80 and 120 columns and a PTY test that presses a favorite chord from the shared `keymap.toml`.

## 7. Documentation, examples and planning records

- [ ] 7.1 Update the documentation:
  - `docs/user-guide.md`: the split button, the quick menu and its digits, the saved-folder star, and favorite shortcuts;
  - `docs/running-helm.md`: the new CLI directives;
  - `docs/tc-migration.md`: TC's Ctrl+D menu mapped to Helm's quick menu, and TC hotlist hotkeys mapped to favorite shortcuts;
  - the keymap documentation: a `keymap.toml` favorite-binding example, the missing-target behavior, the conflict audit and the recovery through `keymap reset --chord`.

  Verify with the existing documentation source tests, or add a source test asserting the new sections.
- [ ] 7.2 Record the split-button interaction state in `design/workspace-refresh/VISUAL-CONTRACT.md`. Update the F2 row's status in FAVORITES.md, PLAN and AGENT-INDEX links, and confirm that `hotlist.toml.example` needs no schema change. Verify by review of the documentation diff.

## 8. Verify, measure and finish

- [ ] 8.1 Run the affected `helm-core`, `helm-api`, `helm-cli` and `helm-tui` tests, scoped Clippy and rustfmt, and the desktop vitest, typecheck and lint. Use only the affected non-soak integration targets and the free-space guard. Verify that everything is green, with any pre-existing failures listed separately.
- [ ] 8.2 Measure warm quick-menu open against the proposed 100 ms p95 and the view update against 50 ms, with 1,000 favorites on recorded reference hardware, and confirm zero provider calls. Verify by recording the numbers and hardware in the evidence README. These are targets, not new P1 gates.
- [ ] 8.3 Store the headless and native e2e evidence, captures, audit tables and platform limits under `design/workspace-refresh/evidence/favorites-quick-access/`. Verify that every spec scenario maps to a test or capture in the README.
- [ ] 8.4 Review and fix the findings, then commit the complete implementation. Verify that every product and visual check passes and the independent final review is ready for completion.

## Finish procedure after all tasks pass

Archive only after every task and every product and visual check passes. Then run
archive-to-adr judgment for the binding-safe keymap arguments and the quick-menu
core view, including whether ADR-0009 (registry argument validation) and ADR-0057
(keymap overlays and precedence) need amendments. ADR-0048 governs
`UpdateSettings`, not `RebindKey`. Commit the archive. This procedure follows
implementation acceptance; it is not claimed by ticking task 8.4 beforehand.
