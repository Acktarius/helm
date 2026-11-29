## Context

See `proposal.md` — Why. Helm already ships the `dir_size_computed` row cache (ADR-0149), the `select.restore_previous` command, `file.create` (ADR-0026), and the F4 external editor launcher (ADR-0044 / ADR-0083). This change completes five small TC daily-ergonomics gaps without introducing new architectural subsystems.

## Goals / Non-Goals

**Goals:**
- Keep `Shift+F4` bound to `file.create` so existing keymaps and headless callers do not break, while giving TC users one-keystroke create-and-edit.
- Reuse the existing async directory-size worker and cancellation token when sizing all directories in a pane, keeping listing navigation non-blocking (P1).
- Expose every action through core commands and `helm-cli` first (P2) with full `FakeVfs` coverage (P4).

**Non-Goals:**
- Changing `Ctrl+L` back to TC's occupied-space dialog (`Ctrl+L` remains inline path edit per `docs/tc-migration.md`).
- Editing remote or archive files created with `Shift+F4` (tracked separately in `remote-and-archive-external-edit`).
- Adding custom selection filters beyond exact extension matching.

## Decisions

1. **Create-and-open stays an option on `file.create`, not a separate command.**
   - *Rationale:* Keeps `Shift+F4 -> file.create` intact (ADR-0026 amended rather than broken). When `open_in_editor` is omitted, core consults `tools.open_created_file_in_editor` (default `false`); explicit `true`/`false` overrides the setting.
   - *Execution:* The create job runs normally through `helm-ops`. Only after the create job completes cleanly does core invoke the existing `file.edit` resolution/launch path on the newly created VPath. If creation fails or is cancelled, no editor is launched. If creation succeeds on a non-local provider, the file stays created and a typed non-fatal editor notice is emitted.
   - *Alternative rejected:* Binding `Shift+F4` to a new `file.create_and_edit` command would break existing scripts and user keymaps that override `file.create`.

2. **All-directory sizing runs sequentially/bounded on the existing dir-size background pool and cancels on navigation or rescan.**
   - *Rationale:* Reuses ADR-0149's `dir_size_computed` row marking and epoch-scoped cache. Directories already marked `dir_size_computed = true` are skipped. Navigating away, refreshing, or re-invoking cancels the in-flight batch cleanly without stalling listing queries.
   - *Alternative rejected:* Spawning one unbounded thread per subdirectory would thrash storage and violate P1 budgets on directories with thousands of subfolders.

3. **Same-extension selection extracts the final extension using the exact same `Ext` column rule already used by `ListingTable`.**
   - *Rationale:* Guarantees what the user sees in the `Ext` column matches what `Alt+Num +` selects. Leading-dot dotfiles with no further dot (`.gitignore`) have an empty extension; selecting same-extension on an extensionless regular file selects extensionless regular files and never selects directories or `..`.

4. **`nav.match_other_pane` copies the active tab's typed `PaneRoute` (ADR-0112), not a raw string path.**
   - *Rationale:* Preserves remote location IDs and archive mount roots cleanly. Bound to `Ctrl+Equal` (unclaimed in `default.toml`, standard across TC-family clones such as Double Commander, since TC's `Ctrl+Left`/`Ctrl+Right` already open cursor-or-current in Helm).

5. **`Num /` binds directly to `select.restore_previous`.**
   - *Rationale:* Matches TC's `Num /` default chord; requires no new command logic, only keymap data + snapshot update + terminal/desktop chord forwarding verification.

## Risks / Trade-offs

- [Alt+Shift+Enter in a directory with huge nested trees could keep background I/O busy] → Enforce the existing per-tab cancellation token on navigation/refresh, expose a cancel trigger (Escape / manual refresh), and cap concurrent directory walks at 1 worker per pane.
- [Default `tools.open_created_file_in_editor = false` means TC users must opt in once] → Desktop and TUI Shift+F4 dialogs show a visible checkbox (remembered or linked to Settings) so discovery is immediate without breaking existing headless tests expecting create-only behavior.
- [Terminal emulators may not distinguish `Num /`, `Alt+Num +`, or `Ctrl+Equal`] → Keep all commands reachable from the command palette (`Ctrl+P`), `helm-cli`, and user `keymap.toml` rebinds, matching Helm's existing terminal keymap policy.
