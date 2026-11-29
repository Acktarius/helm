## Why

Experienced Total Commander users rely on a small cluster of everyday keyboard habits that Helm still leaves out or leaves unbound: creating a new file and jumping straight into the F4 editor (`Shift+F4`), sizing every subfolder in the active pane at once (`Alt+Shift+Enter`), matching the inactive pane to the active folder, selecting/deselecting all files sharing the cursor's extension (`Alt+Num +` / `Alt+Num -`), and restoring the previous selection with `Num /` (the `select.restore_previous` command already exists in core but has no default chord).

## What Changes

- **Shift+F4 create-and-open option:** `file.create` accepts an optional `open_in_editor: bool` argument, paired with a `tools.open_created_file_in_editor` setting (default `false` so existing scripts and ADR-0026 callers stay unchanged; desktop and TUI Shift+F4 dialogs show an "Open in editor" toggle pre-filled from the setting). When enabled, a local created file launches the configured F4 external editor immediately after the create job publishes cleanly; non-local created files succeed and surface the existing typed non-local editor notice without failing creation.
- **Calculate all directory sizes (`Alt+Shift+Enter`):** new `select.calculate_all_dir_sizes` command queues a bounded, cancellable recursive size walk for every uncomputed directory in the active tab's current view, populating the existing `dir_size_computed` row cache (ADR-0149) without changing selection marks.
- **Match inactive pane to active folder (`Ctrl+Equal`):** new `nav.match_other_pane` command opens the active pane's current route/directory in the inactive pane's active tab, honoring remote/archive routes and bounded navigation intent.
- **Select / deselect same extension (`Alt+Num +` / `Alt+Num -`):** new `select.same_extension` and `select.deselect_same_extension` commands add or remove all regular files in the active view whose extension matches the cursor entry's extension (case-insensitive on case-insensitive volumes, exact otherwise; refuses cleanly when the cursor is `..` or a directory).
- **Restore previous selection chord (`Num /`):** bind `Num /` in the default keymap to the existing `select.restore_previous` command.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `keymap`: add default bindings for `Alt+Shift+Enter`, `Ctrl+Equal`, `Alt+Num +`, `Alt+Num -`, and `Num /`; update `Shift+F4` wording to note optional editor launch via `file.create`.
- `selection-model`: add all-directory size calculation and same-extension select/deselect commands over the existing row cache and selection contract.
- `folder-navigation`: add `nav.match_other_pane` to synchronize the inactive pane to the active pane's current route.
- `operation-engine`: document `file.create` optional post-publish editor handoff contract when `open_in_editor` is requested.
- `settings-store`: add `tools.open_created_file_in_editor` (bool, default `false`).
- `frontend-api`: additive `open_in_editor` field on create-file command args and `tools.open_created_file_in_editor` in `ToolsSettingsSnapshot` / `Command::UpdateSettings`.

## Impact

- `crates/helm-core`: new commands in command catalog/dispatch (`select.calculate_all_dir_sizes`, `select.same_extension`, `select.deselect_same_extension`, `nav.match_other_pane`), `FileCreateArgs.open_in_editor`, `tools.open_created_file_in_editor` setting, updated `default.toml`, registry & keymap snapshots.
- `crates/helm-api`: additive settings/command fields and snapshot updates.
- `apps/helm-cli`: `--open-editor` flag on `create`, new workspace/CLI commands for match-pane, all-dir-sizes, and same-extension selection.
- `apps/helm-desktop` & `apps/helm-tui`: Shift+F4 dialog "Open in editor" checkbox, Settings Tools toggle, command palette & keyboard help projections (automatic via registry).
- Docs: update `docs/tc-migration.md` and `docs/user-guide.md`.
