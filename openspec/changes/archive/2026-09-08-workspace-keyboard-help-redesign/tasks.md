## 1. Confirm references and registry contracts

- [x] 1.1 Confirm workspace-settings-menu-redesign is complete and synced; review K01–K12 and SETTINGS-HELP.md, resolve proposed visual approval and record current Help/Keymap lifecycle and native test entry points.
- [x] 1.2 Add failing complete-registry fixtures for multi-binding/unassigned commands, unknown categories and connections.* overrides; implement fixed presentation groups without duplicates or selected-category reordering.

## 2. Implement browsing and search

- [x] 2.1 Add failing tests for title/ID/raw-and-visible-category/live-chord AND search, normalized chord spacing, category intersection, unassigned filter and derived counts; implement the pure projection (K01–K04).
- [x] 2.2 Build the Help dialog header, fixed category navigation, readable grouped rows and all-live-binding keycaps; use plain No shortcut text, stable focus and existing theme tokens.
- [x] 2.3 Add and pass tests for Clear search versus Reset filters, retained query/category/checkbox and polite settled counts; implement the no-results recovery state (K05).
- [x] 2.4 Implement one-at-a-time labelled details disclosures with raw ID/category and Customize this shortcut; verify opening any row never dispatches its command (K09).
- [x] 2.5 Replace sidebar with a category selector below 1000px; keep header/footer visible, scroll results and wrap long names/chords without horizontal overflow (K10/K11).

## 3. Implement loading and recovery

- [x] 3.1 Add failing tests and explicit loading/error/empty-registry states with disabled control semantics, no disabled focus ring, usable dismissal and truthful announcements (K06–K08).
- [x] 3.2 Implement Retry/Reload and technical-error disclosure; retain filters, guard stale/unmounted completions and test repeated failure/recovery.
- [x] 3.3 Implement initial/settled/retry focus rules without stealing user-moved focus; verify the search caret, category controls, details and scrolling retain their normal keyboard behavior.

## 4. Connect Help and Keymap

- [x] 4.1 Add failing lifecycle tests for Help → Keymap → Help transitions, connected/disappeared origins, menu-trigger restoration and uninterrupted workspace suppression; implement one shell-owned context.
- [x] 4.2 Implement general Keymap entry and exact-command ID selection/scroll after loading, retaining all existing editor controls; add missing-target recovery instead of selecting another command (K12).
- [x] 4.3 Add contextual Back to Keyboard Help, preserve Help filters and focus, wait for existing in-flight writes and reload the full live registry; test refusal and successful rebind return.
- [x] 4.4 Ensure Done ends the contextual visit, ordinary Settings has no stale Back action, and independently reopened Help resets its filters; test no nested dialogs or intermediate pane command execution.

## 5. Verify product behavior and visual states

- [x] 5.1 Drive the real toolbar → Help → exact Keymap command → rebind → Back flow; assert the changed binding through the shared query/CLI path, preserved filters and unchanged pane state, then restore the fixture binding.
- [x] 5.2 Exercise capture with a destructive-command chord without executing it; verify existing conflict/displacement/refusal/reset/preset behavior and no Help row executes file work.
- [x] 5.3 Capture K01–K12 plus combined-filter empty recovery, customized/alternative chords, expanded load error, missing Keymap target and return-after-save using existing webview tools.
- [x] 5.4 Check Daylight/Night, neutral Dark, both System resolutions, narrow/short windows, 200% text, contrast, screen-reader labels/status and keyboard-only focus restoration.
- [x] 5.5 Run affected projection/lifecycle/Keymap/frontend tests, type and format checks; run package-scoped Rust tests/Clippy if shared code changes and record e2e domain results explicitly without soak targets.

## 6. Finish the follow-on

- [x] 6.1 Update user help and design evidence/PLAN.md; trace API/CLI/TUI consumers and retain complete-registry/source-of-truth contracts, updating any affected downstream surface.
- [x] 6.2 Complete scenario and visual review, commit, archive after implementation tests pass and perform the required ADR judgment; do not treat artifact readiness as implementation completion.
