## 1. Search projection and geometry

- [x] 1.1 Add failing pure tests and implement focused search presentation types for form focus, absolute result highlight, saturating row/page/Home/End movement, and exact draft editing
- [x] 1.2 Add failing pure tests and implement bounded result/status projection for Starting, Searching, Slow, Complete, Failed, empty, stale, and typed-error states with display-width-safe path clipping
- [x] 1.3 Extend responsive layout test-first for wide and narrow full-screen search form/results geometry and minimum-size no-query geometry across all four semantic themes

## 2. Open, form, and bounded refresh lifecycle

- [ ] 2.1 Wire resolved Alt+F7 / `find.start` success to explicit Search input ownership with active-pane Root prefill; prove failed start leaves form and panes intact
- [ ] 2.2 Wire Tab/Shift+Tab, printable text, Backspace, and form Enter to exact drafts and successful `find.start` restart without leaking field input to browse commands
- [ ] 2.3 Query only the current non-zero result viewport, refresh incomplete visible sessions from the TUI tick path, coalesce requests, and discard stale generations
- [ ] 2.4 Preserve one last-good bounded window across fresh typed query failures and render Failed enumeration separately from clean zero-hit completion

## 3. Results and core actions

- [ ] 3.1 Wire Up/Down/Home/End to saturating absolute result selection and bounded page fetches while proving both pane paths/cursors remain unchanged
- [ ] 3.2 Wire PgUp/PgDn to one visible result page with bounded query counts/lengths and stable highlighting across streaming totals and resized viewports
- [ ] 3.3 Wire result Enter through `find.jump` with the highlighted absolute index, closing only after success and proving the pane lands on the core-selected parent/file
- [ ] 3.4 Wire `f` through `find.feed_to_listbox`, closing only after success and proving compatible same-directory hits become the core-owned pane selection

## 4. Hide, resume, cancel, and rendering hardening

- [ ] 4.1 Wire Alt+F7 while Search is visible to hide without cancel/polling, then reopen a hidden live session through bounded `Query::Find` without redispatching `find.start`; fall back honestly when no session remains
- [ ] 4.2 Wire Esc through `find.cancel`, proving successful `NoFindSession` cleanup and failed-cancel Search ownership; suppress unrelated browse/viewer/job chords throughout Search
- [ ] 4.3 Render form focus, results, progress, completion, failure, stale/error, empty, help, and minimum states through all themes at wide, narrow, and resized geometry without losing drafts, highlight, offset, or pane state
- [ ] 4.4 Add focused regression coverage for current-generation refresh, bounded query work, long/Unicode paths, async fixture readiness, typed command/query errors, and exact post-action state

## 5. Product proof and handoff

- [ ] 5.1 Build the committed dependency-free PTY search harness by reusing the streaming-safe screen model, isolated fixture/settings/queue paths, resize control, work-based waits, self-test, and probe pattern
- [ ] 5.2 Run the real release binary through form start, fixture-specific results, paging, hide/resume, jump, rerun/feed, narrow/wide resize, Esc cleanup, and clean exit; assert domain effects and a green `forge e2e run`
- [ ] 5.3 Update TUI operating docs and V2 progress notes to describe only shipped search behavior, then pass focused tests, TUI Clippy/format, strict OpenSpec validation, spine, syntax, and scoped diff checks
