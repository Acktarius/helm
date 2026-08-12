## 1. Drag semantics and atomic command path

- [x] 1.1 Add a pure in-app drag-intent model with tests for internal-source checks, captured listing generation, cross-pane acceptance, Copy/Move modifier precedence, and terminal cleanup.
- [x] 1.2 Extend `CoreCommandGateway` with a serialized transfer unit and tests for source activation, two-tab identity confirmation, generation-checked cursor placement, and the `file.copy` entry point.
- [x] 1.3 Complete gateway coverage for the `file.move` entry point, stale source/destination refusal, command non-interleaving, failure recovery, and no job command after failed cursor placement.

## 1A. Generation-safe cursor contract

- [x] 1.4 Extend `cursor.to` with an optional listing-generation precondition and typed mismatch error; prove matching, changed-but-in-range, absent-generation compatibility, API serialization/schema snapshot, and downstream CLI/TUI/desktop compatibility.

## 2. File-panel interaction and shell wiring

- [ ] 2.1 Make virtual file rows native in-app drag sources and expose pane-level drag target callbacks, backed by a focused source/wiring regression test.
- [ ] 2.2 Wire shell-owned drag state through both panes into the atomic gateway unit, including explicit copy and move routes, normal post-command refresh, error reporting, and cleanup in every terminal path.
- [ ] 2.3 Add token-based destination/effect feedback with stable test hooks, no layout movement, reduced-motion-safe behavior, and frontend tests for valid, refused, cancelled, and failed states.

## 3. Real-WebKit acceptance contract

- [ ] 3.1 Add isolated source/destination fixtures and a packaged-WebKit drag helper that uses production drag events and waits on work/listing state rather than wall-clock guesses.
- [ ] 3.2 Prove default copy preserves source bytes, Shift-move removes the source after landing identical bytes, and selected multi-entry drag operates on the chosen set.
- [ ] 3.3 Prove same-pane and stale-tab drops have no filesystem effect, destination feedback clears, and the guarded command-call-site inventory includes the new gateway-owned route.

## 4. Product proof and documentation

- [ ] 4.1 Update the user guide, desktop-running notes, command-boundary documentation, and V2 plan to describe in-app destinations, modifiers, selection precedence, keyboard equivalents, and the OS drag-out non-goal; add a docs contract test.
- [ ] 4.2 Run focused frontend tests, typecheck, contrast, row-motion, desktop Rust tests, command-boundary audit, formatting, lint, and production asset/release builds; fix only regressions from this change.
- [ ] 4.3 Run the Forge product loop against the exact packaged Tauri/WebKit binary and record green evidence for durable copy, move, chosen-set, refused-drop, and feedback-cleanup outcomes.
