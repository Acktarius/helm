## 1. Reconcile the completed desktop chain

- [x] 1.1 Confirm workspace-favorites-navigation (8b) is completed and synced, transitively Find (8a), network recovery and orders 5–7; reconcile final helm-tui queue/network/favorites deltas before implementing this change.
- [x] 1.2 Map T01–T08 to final core/API settings, keymap, viewer, job and route contracts; record missing fields explicitly and add shared deltas/CLI tests if required.
- [x] 1.3 Capture the current TUI and inventory TestBackend and archived V2-c PTY controls; record actual harness paths, baseline failures and any infrastructure gap before adding infrastructure.

## 2. Establish terminal layout and state styling

- [x] 2.1 Add failing geometry tests for 120×36, 80×24, 60×20, 24×6 and unusable dimensions; preserve at least 15 idle file rows at 80×24 and no content queries below useful geometry.
- [x] 2.2 Implement identity/path/columns/footer and activity/action rectangles; collapse optional chrome at short heights and derive query windows from final body rectangles.
- [x] 2.3 Add independent cursor/selection markers and active/inactive styles; verify all combinations including selected cursor in both panes.
- [x] 2.4 Complete tested Daylight/Night mappings, System and named-color fallback; check explicit palette contrast, monochrome meaning, ASCII fallback and readable metadata.

## 3. Rebuild the file workspace

- [x] 3.1 Render adaptive aligned columns, display-width-aware clipping and escaped controls; test CJK, combining marks, emoji, long names and column-collapse thresholds.
- [x] 3.2 Render active tabs, bounded overflow, useful paths and one summary/capacity footer; test unknown capacity and prove chrome never triggers full-listing reads.
- [x] 3.3 Place live quick filter within its owning pane and live hints at the bottom; preserve exact-tab filtering, Escape/Enter semantics, terminal keymap and narrow-pane switching.
- [x] 3.4 Cover empty/loading/failed/unavailable listings and resize with cell/style snapshots; prove cursor, selection, scroll and filters survive through the existing shell PTY loop.

## 4. Make prompts and decisions readable

- [x] 4.1 Replace status-line name prompts with bounded dialogs; preserve names, command args, validation, focus return and F7/rename domain effects.
- [x] 4.2 Render trash/permanent-delete/cancel confirmations with inspectable full targets and fixed actions; preserve y/n, core policy and non-destructive initial focus with regression tests that fail first.
- [x] 4.3 Render conflict facts and valid choices; preserve job ID, Escape-without-resolution, long safety text, resize drafts and input ownership under background updates.

## 5. Redesign operations and recovery

- [ ] 5.1 Build one/two/many activity bands with short-height collapse, attention priority and truthful Undo; test unknown totals, unavailable writes and authoritative counts.
- [ ] 5.2 Rebuild Jobs as Active/History with stable selected IDs and bounded windows; preserve state-valid controls, ordinary/recovered resume and confirmed cancellation.
- [ ] 5.3 Add selected-job overall/current-file progress, paths, observed rate/time and bounded outcomes; use split/stacked detail and query it only while visible.
- [ ] 5.4 Integrate shared waiting/retry/failure observations; prove late updates cannot retarget actions, revive terminal jobs or create another retry loop.
- [ ] 5.5 Extend real-terminal copy/conflict/queue acceptance to assert exact destination bytes, addressed controls, history/detail state and durable job outcomes.

## 6. Redesign find, viewer and network screens

- [ ] 6.1 Restyle find fields/results/status/actions with narrow adaptation; consume 8a's close-results and stopped/query observations, preserve TUI Escape-to-cancel, bounds, errors, hide/resume, jump/feed and cleanup, then run its PTY loop including fed-pane close restoration.
- [ ] 6.2 Restyle full viewer and quick view; expose shared search and line/offset navigation with validation/no-match states, bounded reads and exact pane restoration in PTY tests.
- [ ] 6.3 Rebuild Locations, typed Network/server routes and saved list/detail against completed shared contracts; cover partial discovery, share errors and saved/discovered/mounted identity.
- [ ] 6.4 Adapt connection editor, sign-in/trust, OS handoff and recovery to terminal dialogs; preserve secrets, changed-key refusal, stale actions, busy disconnect and local responsiveness.
- [ ] 6.5 Extend the existing connection PTY/SFTP fixture through redesigned screens and recovery; assert stored records, exact remote content and trust refusal, recording platform limits.

- [ ] 6.6 Build the terminal Favorites & folders picker from 8b's bounded queries and captured intents: search-first Ctrl+D, source filters, local completion, full-path inspection, explicit pane/tab actions, fixed favorite quick keys and resize/focus retention; test terminal-safe binding alternatives and zero provider calls for warm search.
- [ ] 6.7 Add separate favorites management with shared save/edit/group/reorder/remove/Undo and revision conflicts, explicit Save/Cancel and dirty-draft protection; cover duplicate labels, empty/no-match/limits, store failures and shared remote repair without a terminal-owned store.
- [ ] 6.8 Extend existing PTY acceptance and cell/style snapshots for favorites add/restart/query/open, same-name targets, new/other-pane selection preservation, manager conflicts and remote reconnect; update TUI.md/preview state coverage and capture actual terminal evidence before final visual acceptance.

## 7. Add Settings and Keyboard Help presentation

- [ ] 7.1 Build Appearance/Keymap/Tools/General navigation, settings search and bounded terminal sample from shared typed state; preserve desktop-only values and theme IDs.
- [ ] 7.2 Add editing, validation and load/save/retry feedback; test persisted read-back, unrelated-preference preservation and failed writes with isolated stores.
- [ ] 7.3 Build category/search/unassigned Help from the live terminal catalog, details and Keymap round trip; prove rebound hints and restored search/position.
- [ ] 7.4 Restyle Commands with consistent focus/empty/error states, live bindings and existing dispatch; document unsupported actions and any explicit new terminal binding data.
- [ ] 7.5 Extend existing PTY acceptance for Settings save/reopen, failed save and Help/Keymap; assert stored values and resulting command behavior.

## 8. Verify visual quality and finish

- [ ] 8.1 Run cargo test -p helm-tui, scoped Clippy and formatting plus affected core/API/CLI suites; prove new shared behavior through helm-cli and omit unrequested soak runs.
- [ ] 8.2 Capture real T01–T08 and required variants across Daylight/Night/Dark/System, RGB/ANSI/monochrome and wide/narrow/minimum sizes; inspect cell/style snapshots, bounds and terminal images.
- [ ] 8.3 Run affected and extended PTY journeys; record actual e2e outcomes, domain assertions, binary/terminal/fixture provenance and platform limits under design/workspace-refresh/evidence/workspace-tui-redesign/.
- [ ] 8.4 Compare real captures against TUI.md and the proposed preview, resolve material differences and record user decisions before accepting terminal regression goldens.
- [ ] 8.5 Update running-helm, user-guide, terminal keymap documentation, PLAN and AGENT-INDEX to actual behavior/archive links; account for desktop/API/CLI/spec consumers.
- [ ] 8.6 Review and fix findings, commit implementation, then archive only after all tasks and product loops pass; perform archive-to-adr judgment and commit the archive.

## Expanded Find handoff from order 8a

- [ ] Reconcile T04 and shared command access with the September 9 Find criteria/preset/refinement contracts after 8a sync; extend terminal tests for new arguments, stable hit targets and skip/partial states while preserving TUI Escape cancellation. Update the terminal preview/acceptance matrix before claiming these controls delivered.
