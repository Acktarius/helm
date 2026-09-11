Implementation pending. Dependencies and decisions are in [design.md](design.md). Use existing native input infrastructure; if a required path needs new infrastructure, follow the repository’s product-loop approval rule before building it.

## 1. Edit lifecycle and core intent

- [x] 1.1 Confirm operation reconciliation is available; map current single-rename command/prompt and queued Ask/Undo behavior before changing its presentation.
- [x] 1.2 Add failing tests for captured single-target intent, unchanged names, invalid basenames, collisions and target replacement; implement core validation through existing mutation boundaries.
- [x] 1.3 Add editor lifecycle tests for prefill/stem selection, dotfiles/compound extensions, Enter once, Escape, IME and text shortcut ownership.
- [x] 1.4 Implement the accessible inline input with fixed row geometry and exact initial selection; retain the multi-rename preview path.

## 2. Draft and outcome handling

- [x] 2.1 Implement a single suspended draft with visible Resume/Discard for click-away, row recycling and pane/tab navigation; cover starting another rename and closing the originating tab.
- [x] 2.2 Bind draft attachment to validated edit identity across refresh; show disappearance/replacement errors and preserve draft text for copy/discard without retargeting.
- [x] 2.3 Integrate pending job state, preflight errors, late Ask conflicts and failed-job draft recovery; prevent duplicate pending submissions and implicit overwrite.
- [x] 2.4 Follow successful rename using operation reconciliation and preserve global Undo; update shell gateway routing/inventory and any shared API snapshots/consumers.

## 3. Product verification and delivery

- [ ] 3.1 Prove the underlying rename, collision refusal, sorted cursor continuity and Undo through helm-cli with real filesystem assertions.
- [ ] 3.2 Use native Shift+F6 and context-menu Rename to test save/cancel, input selection, long names, errors, scrolling, resize and refresh with both panes and 1024×640/1280×800 fixtures.
- [ ] 3.3 With item activation integrated, rename a harmless executable and press Enter; assert the name changes and no launch marker is produced.
- [ ] 3.4 Update existing chained/rename UI tests to operate the inline input, run narrow suites and formatting/clippy, and document single versus batch rename.
- [ ] 3.5 Record actual native results, build/platform and limitations in e2e.json; append audit fix verification, validate strictly, and archive with ADR judgment only after all implementation checks pass.
