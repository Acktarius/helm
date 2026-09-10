All 19 tasks are complete, including independently reviewed final corrections and renewed workspace/product verification. Dependencies and decisions are in [design.md](design.md). Use existing native input infrastructure; if a required path needs new infrastructure, follow the repository’s product-loop approval rule before building it.

## 1. Captured operation state

- [x] 1.1 Confirm pane-selection-contract is available and trace accepted request scope from copy-move-dialog plus the existing per-file job outcomes.
- [x] 1.2 Add failing core regressions for complete/partial/skipped/cancelled copies, marks while running, newer selection input and overlapping job reconciliation.
- [x] 1.3 Implement core-owned source/revision capture and guarded outcome reconciliation without exporting unbounded source sets.
- [x] 1.4 Add failing tests for explicit Restore previous selection, generic refresh invalidation, same-name replacement and old-epoch ID refusal; implement one bounded-lifetime snapshot per tab and the command.

## 2. Cursor and clipboard continuity

- [x] 2.1 Add failing removal/rename regressions for middle/tail rows, empty roots, parent-only directories, changed sort/filter, background pane/tab navigation and both watch/completion orders.
- [x] 2.2 Implement nearest-survivor and confirmed-rename cursor reconciliation using fresh verified identities; keep generic epoch reset safety.
- [x] 2.3 Add clipboard regressions for staging marks, partial Cut results, accepted-offer re-paste and newer clipboard ownership; wire distinct pending-cut state.
- [x] 2.4 Expose restore and outcome feedback in the pane through the shared gateway; update any bounded API fields, schema snapshots and CLI/TUI consumers.

## 3. Product verification and delivery

- [x] 3.1 Exercise Copy/Move/Delete/Rename and Restore through helm-cli, asserting disk outcomes and core current-row/selection state; prove partial and raced cases with FakeVfs.
- [x] 3.2 Repeat native Copy, Shift-Move, trash/Undo, rename/Undo, Cut/Paste and explicit selection restore with clicks/keys on the isolated desktop, including new input during a running job.
- [x] 3.3 Run narrow affected Rust/frontend tests and formatting/clippy; update user guidance for copy completion, retryable items, restore and cut state.
- [x] 3.4 Record real e2e outcomes and provider identity limitations in e2e.json and append audit fix evidence; do not label uncertain re-selection successful.
- [x] 3.5 Validate strictly, reconcile overlapping deltas, then archive only after completion and carry out the ADR judgment.
- [x] 3.6 Prove and fix rename destination identity: a same-name replacement after successful rename must not become the current item; verify positive local rename through CLI.
- [x] 3.7 Prove and fix pending-cut slot reuse: verify staged row identity under the listing lock during rendering and operation capture so unrelated replacements never inherit cut state.
- [x] 3.8 Prove and fix staged clipboard ownership tracking: observe unpasted offers, preserve newer offers after an older consumed Cut, and observe ownership independently of atomic-clear support.
- [x] 3.9 Fix native pane refresh wiring: completed and partial Copy must update source marks and restore availability, clipboard staging must update pending-cut rows without another pane input, and the context-menu Restore action must restore the full saved set; re-run the failing native flows.

- [x] 3.10 Capture source row identity at accepted submission and refuse same-epoch replacements in later Copy restore snapshots; prove replacement before reconciliation with a failing regression.
- [x] 3.11 Include independently staged Cut sources in partial-job outcome proof even when marks are cleared and cursor moved elsewhere; prove successful sources lose pending-cut before watch delivery.
