## 1. Typed split setting and transport

- [x] 1.1 Test-drive `ui.pane_split_percent` through defaulting, 25–75 validation, v1 TOML round-trip, atomic rejection, old-binary compatibility, and the committed settings example.
- [x] 1.2 Test-drive the field through `helm-api` Settings/UpdateSettings, dispatch conversion, the public schema snapshot, and regenerated desktop TypeScript.
- [x] 1.3 Test-drive CLI/config consumers through headless query/update and partial-update atomicity, then run the narrow shared-contract suites.

## 2. Atomic modifier selection

- [x] 2.1 Test-drive `select.toggle_at` from epoch-safe view resolution through args/catalog/handler, cursor movement, non-destructive invalid-index errors, and registry snapshots.
- [x] 2.2 Test-drive `select.range_to` for replace/additive ranges, missing anchors, filtered selections, invalid indices, and a racing rescan.
- [x] 2.3 Test-drive the API/CLI command paths through fresh queries that prove selected basenames and cursor, then update downstream registry consumers.

## 3. Opaque tab activation

- [x] 3.1 Test-drive `tab.activate { tab }` through args/catalog/workspace behavior for same-pane, inactive-pane, idempotent, and unknown ids.
- [x] 3.2 Test-drive the API/CLI path through fresh Workspace queries proving active side/tab changes while sibling tab state remains intact.

## 4. Desktop row and tab interaction

- [x] 4.1 Test-drive mouse-modifier routing and inactive-pane sequencing to the approved core commands, keeping cursor/selection refresh window-scoped.
- [x] 4.2 Test-drive accessible tab activation and close controls using opaque ids, including background-close propagation behavior.
- [x] 4.3 Extend desktop bridge-purity/structural guards for the new production callers and run scoped frontend plus `helm-desktop` tests.

## 5. Accessible persisted splitter

- [x] 5.1 Test-drive pure pointer-to-percent conversion, clamping, keyboard steps/reset, and persistence sequencing.
- [x] 5.2 Test-drive and implement the separator component with pointer capture, ARIA values, keyboard input, and no row motion.
- [x] 5.3 Test-drive boot loading, completion-only persistence, and typed failure surfacing against the shared settings field.
- [x] 5.4 Add responsive/focus/error styles using existing role tokens and pass typecheck, contrast, and row-motion gates.

## 6. Product-loop acceptance and documentation

- [ ] 6.1 Add a real-webview Playwright fixture/spec that proves modifier selection and tab activation through fresh core state.
- [ ] 6.2 Extend the spec to prove pointer/keyboard splitter behavior and restart persistence through the isolated settings file.
- [ ] 6.3 Update running/user/config documentation and record downstream desktop, CLI, TUI, API snapshot, and OpenSpec consumer checks.
- [ ] 6.4 Run the scoped Rust/frontend suites and the planned product loop via `forge e2e run`; record green evidence with no unresolved deferrals.
