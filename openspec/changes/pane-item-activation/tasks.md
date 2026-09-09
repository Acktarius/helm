Implementation pending. Dependencies and decisions are in [design.md](design.md). Use existing native input infrastructure; if a required path needs new infrastructure, follow the repository’s product-loop approval rule before building it.

## 1. Shared activation contract

- [ ] 1.1 Add failing core/platform regressions for ordinary files, direct executables, folders, archives, parent rows, Find reveal behavior and unrelated marked files.
- [ ] 1.2 Implement file.activate target preparation using coherent source identity/generation validation; preserve explicit nav.enter and existing open_system/SMB behavior.
- [ ] 1.3 Implement on-demand executable classification and platform launch plans with exact argv/native APIs, working-directory rules, typed errors and no workspace-lock blocking.
- [ ] 1.4 Add path/permission/missing-handler/stale-source tests and fake-platform assertions for one launch only; document the supported runnable-type matrix per OS.

## 2. Input and consumers

- [ ] 2.1 Bind default pane Enter and native row double-click to shared activation; consume checkbox/menu/editor events so they cannot trigger activation.
- [ ] 2.2 Update registry, keymap/schema snapshots, CLI execution and TUI consumer behavior while retaining user overrides, F3/F4 and navigation-only bindings.
- [ ] 2.3 Route actionable failures to the existing UI error surface and replace ordinary-file menu wording that currently suggests only directory/archive entry.

## 3. Product verification and delivery

- [ ] 3.1 Inspect existing associated-app and native process-marker fixture support before implementation; if new harness infrastructure is needed, scope it and obtain the project-required approval before building it.
- [ ] 3.2 Prove shared activation through helm-cli and controlled associated-handler/harmless executable fixtures; assert target paths and exactly one marker rather than printed success.
- [ ] 3.3 Use real native double-click and Enter in both panes, with other files marked; verify association opening, execution, directories/archives and failure feedback.
- [ ] 3.4 When inline rename is available, prove Enter saves a runnable filename without creating its launch marker; retain input-ownership regression before that integration.
- [ ] 3.5 Run narrow core/platform/API/CLI/frontend tests and formatting/clippy; record native OS coverage separately from unit/compile coverage in docs and e2e.json.
- [ ] 3.6 Validate strictly and rebase shared deltas before archive; archive only after verified implementation and perform the ADR judgment.
