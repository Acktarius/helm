## 1. Core: context menus never change marks

- [x] 1.1 Rewrite `prepare_context_target` / `release_context_scope` (`selection.rs`) and `CapturedContextScope` (`tab.rs`): prepare never writes the selection; record `target: Some(row)` only for an indexed prepare on an unmarked content row; `..` and keyboard prepares leave marks alone; `ContextScope.count` = 1 for a row target, else marks (or 1 for the cursor row); release only ends the scope; delete `replaced_selection` and its helpers. Verify with FakeVfs tests for every `selection-model` scenario (marked target, unmarked target, dismiss, keyboard, parent row, stale) and update the tests that asserted the old replace/restore rule; `cargo test -p helm-core selection` passes.
- [x] 1.2 Add the tab's single "action selection" accessor (marks, or empty while a live row target exists: same token, generation, source, epoch, selection revision, cursor on target) and switch every target-resolving `selection()` reader to it — `chosen_paths`, `capture_chosen_scope`, the `interchange.rs` export, `transfer.rs`, `file_diff.rs`, `find.rs`, `navigation.rs`/`tab.rs` captures — leaving mark-as-mark readers (reconcile, persistence, display) alone. Verify with tests: under a live row target `chosen_paths` and Copy Path export return only the row; after release, after a cursor move, and after a selection change they return the marks.
- [x] 1.3 Make captured resolvers (`chosen_paths_captured` and any other `resolve_captured_chosen*` caller) pass empty ids when the capture carries a cursor token. Verify with a test that captures during a live row target, releases the scope, and resolves to the row alone while the marks stay; and that a capture whose selection changed still refuses as stale.
- [x] 1.4 Update `select.context_prepare` / `select.context_release` doc text and the registry and API schema snapshots deliberately. Verify `cargo test -p helm-api` and the helm-core keymap registry snapshot test pass with reviewed snapshot diffs.

## 2. Headless product loop and TUI

- [x] 2.1 Update helm-cli tests that encode the old rule (`selection_context.rs`, `selection_product_loop.rs`, `pane_mouse_actions_product.rs`, others found by grep for `context_prepare`/`context_release`) and add a product-loop test: mark two files, indexed `select.context_prepare` on a third, run `file.copy`, assert the job copied only the third file and the two marks remain; then `select.context_release` and `file.copy_path` export the two marked files. Verify the affected `cargo test -p helm-cli --test …` targets pass.
- [x] 2.2 Check helm-tui's use of `select.context_prepare` and its tests; update any assertion of replaced marks. Verify `cargo test -p helm-tui context` passes.

## 3. Desktop

- [x] 3.1 Release the context scope after a routed menu action settles (as well as on dismiss) in the context-menu orchestration, and remove comments describing mark restoration. Verify with a vitest unit test that pins release after the action's route promise resolves and still releases on dismiss; `npm test` for the touched specs passes.
- [x] 3.2 Add the Playwright scenario "Right-click on an unmarked row leaves marks alone" to the real-webview context-menu spec (mark two fixture rows, right-click a third, run a row action, assert effect on the third only and marks still rendered). Verify it type-checks and lints in `apps/helm-desktop/frontend`; record that the WebKitGTK suite runs on Linux CI.
- [x] 3.3 Update user docs that describe the right-click rule (`docs/running-helm.md` and any desktop doc found by grep). Verify the docs state the Total Commander rule and no doc still says right-click replaces marks.

## 4. Product-loop acceptance

- [x] 4.1 Run the product loop: the helm-cli loop from 2.1 via `forge e2e run`, plus a Windows CDP drive of the release desktop build (mark two rows, right-click a third, Copy Path, check clipboard text and that the two rows still render marked and the third does not). Verify `forge e2e run` is green and record the CDP result.
