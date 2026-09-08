## 1. Confirm the implementation boundary

- [ ] 1.1 Confirm workspace-shell-redesign is complete and synced; read its final toolbar/menu requirements and record the baseline without reopening completed shell work.
- [ ] 1.2 Review S01–S07 and SETTINGS-HELP.md, resolve proposed visual approval, and map existing toolbar, overlay, theme-store and error owners to the acceptance states.

## 2. Build the routed popover

- [ ] 2.1 Add failing regressions for live action titles/bindings, missing/unbound commands and Settings/Help/Appearance routing; replace the theme-cycle roster row while retaining the command elsewhere.
- [ ] 2.2 Implement grouped popover actions and four typed theme choices using existing tokens/icons; verify every action uses the shared command/overlay path.
- [ ] 2.3 Add and pass keyboard tests for opening, Tab order, arrow highlight without writes, explicit theme commit, Escape, outside click and focus departure.
- [ ] 2.4 Keep Settings reachable with hidden fn-bar and narrow toolbar; clamp popover bounds and implement contained scrolling for short windows, with measured viewport tests (S01/S02/S05).

## 3. Share truthful theme state

- [ ] 3.1 Add failing read-state tests, then load the current typed theme on each open; render loading/read failure/Retry without guessing a default (S06/S07).
- [ ] 3.2 Add failing persistence-state tests, then serialize writes and distinguish current/highlight/pending state; retain the last saved theme until success (S03).
- [ ] 3.3 Implement inline save failure and exact-value Retry; test store refusal leaves the applied and saved theme unchanged (S04).
- [ ] 3.4 Preserve dispatched writes and shell-owned late errors across dismissal; test close/reopen, stale read completion and repeated activation while saving.
- [ ] 3.5 Verify Appearance and menu both reflect CLI/other-surface changes and System follows device appearance while retaining the System stored choice.

## 4. Prove the real product flow

- [ ] 4.1 Drive the real toolbar to Settings, Help and Appearance; assert origin focus, suppressed pane commands and unchanged pane cursor/selection/scroll.
- [ ] 4.2 Change a theme through the real menu, inspect the typed persisted value with the existing CLI path, restart and reopen; repeat with injected read/write refusal and a late failure.
- [ ] 4.3 Capture and compare S01–S07 in the existing webview harness, including Night, neutral Dark, both System resolutions, 960×720 and a short window; check 200% text, keyboard access and contrast.
- [ ] 4.4 Run affected frontend tests/type checks/format checks; run narrow Rust tests and Clippy if shared core code changes. Record the e2e domain outcomes and visual limitations explicitly; do not run soak targets.

## 5. Finish and hand off

- [ ] 5.1 Update user docs, design evidence and PLAN.md; confirm command IDs, API shapes, CLI/TUI contracts and existing preferences remain compatible, updating consumers if necessary.
- [ ] 5.2 Verify all menu scenarios, commit the implementation, archive the change after tests pass and perform the required ADR judgment; then release the dependency for workspace-keyboard-help-redesign.
