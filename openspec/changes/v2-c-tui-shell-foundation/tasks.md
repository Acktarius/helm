## 1. Terminal command contract

- [x] 1.1 Implement the enumerable, no-argument `queue.panel_open` registry entry and successful zero-mutation UI-entry dispatch test-first
- [x] 1.2 Implement the terminal-only F2 data binding test-first, proving unchanged base F2, preserved F3–F8/navigation bindings, and a user override that replaces or masks F2
- [x] 1.3 Update deliberate command/keymap snapshots and documentation for the registry entry and terminal binding

## 2. Theme and responsive shell frame

- [ ] 2.1 Add failing pure tests and implement `TuiTheme` role maps for system, dark, light, and Night Helm, including monochrome-distinct state markers and system fallback on settings failure
- [ ] 2.2 Add failing pure tests and implement responsive layout calculation for 120×36, 80×24, narrow active-pane-only, full-screen jobs, and minimum-size fallback with no zero-row window
- [ ] 2.3 Wire the queried persisted theme and responsive geometry into every existing pane, row, prompt, status, and error renderer; add stable render snapshots for the required sizes/themes

## 3. Live quick filter

- [ ] 3.1 Implement quick-filter input state test-first for core-resolved Ctrl+F, seeded filter text, live edits, Backspace, Enter-keep, Esc-clear, pane/tab targeting, and rejected-edit focus/error behavior
- [ ] 3.2 Implement quick-filter mode and wire every edit/clear through `Command::SetFilter`, then re-query the addressed core tab/window without storing authoritative filtered rows
- [ ] 3.3 Harden quick filtering test-first for subset counts, independent tab filters, typed failures, and narrow-layout availability, adding the needed integration/render regression coverage and minimal fixes

## 4. Queue progress strip and invalidation

- [ ] 4.1 Add failing pure tests and implement bounded queue aggregation: awaiting-decision, failure, active byte/item progress, indeterminate totals, idle, and writes-unavailable priority
- [ ] 4.2 Render the always-visible themed progress strip in dual- and single-pane layouts without reducing listing windows to zero; add aggregate and unavailable-state snapshots
- [ ] 4.3 Wire `JobUpdated` to refresh bounded Jobs/affected Job state, refresh JobErrors only while visible, coalesce redundant presentation refreshes, and prove job events alone never query list windows

## 5. Full job panel and control wiring

- [ ] 5.1 Implement job-panel presentation state test-first for full-screen open/close, bounded selection/scrolling, lazy error details, allowed actions, vanished ids, and non-color status cues
- [ ] 5.2 Implement the full-screen job list, selected-job summary, bounded `Query::JobErrors` detail view, action menu, and actionable failure rendering
- [ ] 5.3 Wire each production control entry point to its existing domain pipeline—running→PauseJob, paused→ResumeJob, awaiting-resume→ResumeRecovered, non-terminal→CancelJob—and assert queried state transitions
- [ ] 5.4 Wire parked conflict entry points to Skip/Overwrite/Rename/Fail through `ResolveConflict`, preserving existing keys and proving dismiss-without-decision leaves the job parked

## 6. Product proof and handoff

- [ ] 6.1 Build the approved committed pseudo-terminal acceptance harness with isolated root/queue/settings, work-based waits, terminal resize coverage, and a probe command; record it with `forge e2e harness`
- [ ] 6.2 Author the V2-c shell product loop to drive the real binary through browse→filter→copy→F2 jobs→control/conflict and assert filtered render state, queried terminal job state, and exact destination bytes
- [ ] 6.3 Run the product-loop acceptance with a green `forge e2e run`, then update `docs/running-helm.md` and V2 progress notes to describe only the shipped shell-foundation behavior
