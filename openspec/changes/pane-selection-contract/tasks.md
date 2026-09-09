Implementation pending. Dependencies and decisions are in [design.md](design.md). Use existing native input infrastructure; if a required path needs new infrastructure, follow the repository’s product-loop approval rule before building it.

## 1. Core selection and API

- [x] 1.1 Add failing core regressions for 10,000-item totals across windows/filtering, hidden marks, unknown directory sizes and flagged parent exclusions; assert repeat-query work counts.
- [x] 1.2 Implement revision-keyed whole-selection summaries and the bounded API/query; update snapshots and CLI/desktop/TUI decoding together.
- [x] 1.3 Add failing range regressions for extension, reversal, Ctrl+Shift baseline preservation, offscreen pages, boundaries and sort/filter/rescan races.
- [x] 1.4 Implement core keyboard anchors, range commands and default bindings; retain existing pointer/Insert/Space/pattern behavior and user overrides.
- [x] 1.5 Add failing context-target regressions for marked/unmarked/hidden rows and changed menu scope; implement atomic scope preparation and validation.

## 2. Desktop interaction

- [x] 2.1 Wire the footer to core totals and show hidden/unknown scope without downloading a full selection.
- [x] 2.2 Make row checkboxes named accessible toggles; verify inactive-pane activation, modifiers, event propagation and no double-click launch.
- [x] 2.3 Route pointer and keyboard context menus through the gateway using captured targets and visible name/count; coordinate copy-move-dialog preflight.
- [x] 2.4 Apply arrow cursor and actual WebKit text-selection suppression to normal rows while preserving editors/viewers.

## 3. Product verification and delivery

- [x] 3.1 Prove whole-selection queries, range commands and captured Copy outcomes through helm-cli; assert all intended files and no unintended files.
- [x] 3.2 Extend existing native-input acceptance with empty/six/10,000-file fixtures, checkbox clicks, right-click targets, Shift keys, I-beam inspection and text-selection checks on an isolated display.
- [x] 3.3 Run affected core/API/CLI tests, frontend interaction tests and scoped Rust formatting/clippy; update keymap docs, command inventory and API consumers.
- [x] 3.4 Record native build hash, platform, screenshots, filesystem checks and actual e2e outcome in e2e.json; append fix verification to the audit without rewriting historical observations.
- [ ] 3.5 Validate the change strictly and reconcile shared deltas with pane-parent-entry and landed changes before marking implementation complete; archive only after all tasks pass and perform the required ADR judgment.
