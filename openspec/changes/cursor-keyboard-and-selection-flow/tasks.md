## 1. Cursor and filter regressions

- [x] 1.1 Reproduce startup/early/restore cursor and filter-result failures in deterministic core tests, then implement and pass them while preserving newer user input.
- [x] 1.2 Reproduce and fix empty-folder parent rendering and Enter/Down/Escape filter focus; verify rendered DOM and stale-tab/refusal tests.
- [x] 1.3 Reproduce rename/new-folder cursor loss in owned native fixtures; implement safe originating-tab arrival and verify operation/replacement/user-input race regressions.

## 2. Filename quick search

- [x] 2.1 Implement core per-tab prefix/edit/cycle behavior with work/Unicode/timeout/filter/mark tests and public CLI domain assertions.
- [x] 2.2 Add typed persistent Typing/Ctrl+Alt/Off mode and public bounded observations; verify compatibility, schema snapshots and settings examples.
- [x] 2.3 Wire desktop/TUI input and search feedback, clarify preview-content search, and verify editable/IME/modal/shortcut ownership and native file-list input.

## 3. Selection and session responsiveness

- [x] 3.1 Add failed-first work-count tests for deferred bounded session capture, the 1,000-name cap, stale slot safety, bounded workers and flush ordering; implement and pass them.
- [x] 3.2 Make clean whole-selection reconciliation independent of per-item capture limits; verify small/large jobs, incomplete results and newer-selection guards through core/CLI tests.
- [x] 3.3 Implement bounded cursor/selection display previews with ordered acknowledgement and refusal/source/view reset; verify delayed DOM input and native large-selection responsiveness.

## 4. Verification and finish

- [x] 4.1 Run affected Rust/frontend tests, formatting, Clippy and downstream CLI/TUI checks; record outcomes and pre-existing failures separately.
- [x] 4.2 Build updated native desktop/CLI and run complete owned-fixture and read-only large-source product loops, preserving initial-loading/refresh behavior; retain explicit e2e receipts.
- [x] 4.3 Update audit/user docs, prepare the ADR decisions, and commit coherent implementation units.

After every implementation task passes, finish by archiving the change and recording/committing the prepared ADR decisions, as required by AGENTS.md. This is the finalization step, outside the implementation checklist.
