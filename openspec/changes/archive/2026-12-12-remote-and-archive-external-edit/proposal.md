## Why

Total Commander users routinely press `F4` on a config file over SFTP or a text file inside a `.zip` archive, edit it in their chosen editor, save, and have the file manager detect the save and upload/re-pack it cleanly. Today Helm's `file.edit` refuses all non-local VFS targets (`external-editor` spec / ADR-0044), forcing manual copy-out, edit, and copy-back every time.

## What Changes

- **Tracked `EditSession` lifecycle for writable non-local files:** when `file.edit` targets a regular file on a writable non-local provider (such as SFTP or a mounted writable `.zip`/`.tar`/`.tar.gz` archive), core materializes the file into a private per-session temp directory (user-only permissions), records its initial content hash and source metadata, and launches the resolved F4 external editor on that temp file.
- **Change detection and safe save-back with conflict checks:** core monitors active edit sessions for local temp-file modifications (debounced watcher/poll). When saved, Helm checks whether the remote/archive source changed since download:
  - By default (configurable via `tools.remote_edit_sync_mode = "prompt" | "auto"`), Helm surfaces an explicit "Upload / Re-pack changes" prompt (and always prompts if the source diverged remotely so concurrent edits are never silently clobbered).
  - Confirmed save-back executes as an ordinary `helm-ops` write job using `atomic_publish`, reporting progress and errors truthfully.
- **Session inspection, discard, and cleanup:** expose `Query::EditSessions` and commands `edit_session.sync`, `edit_session.discard`, and `edit_session.close` so users can see open remote/archive edits in CLI, Desktop, and TUI, force a re-upload, discard local changes, or close and securely delete the temp copy (plus orphan sweep on workspace startup).
- **Read-only non-local providers and directories remain refused:** read-only archives (`.7z`, `.rar`), read-only remotes, and directories still fail cleanly with a typed refusal and action hint.

## Capabilities

### New Capabilities

- `remote-edit-session`: Core-owned temp-materialized F4 edit sessions with change detection, conflict-checked write-back through `helm-ops`, and temp-file cleanup.

### Modified Capabilities

- `external-editor`: allow `file.edit` on writable non-local regular files via tracked edit sessions while keeping read-only non-local targets and directories refused.
- `settings-store`: add `tools.remote_edit_sync_mode` (`prompt` default, or `auto`) and `tools.remote_edit_max_bytes` safety cap.
- `frontend-api`: additive `Query::EditSessions`, `EditSessionSnapshot`, `edit_session.*` commands, and edit-session change events.

## Impact

- `crates/helm-platform`: private per-session temp-file creation with restrictive OS permissions (`0600` on Unix / user-only ACL on Windows) and orphan cleanup helper.
- `crates/helm-core`: `EditSessionManager`, debounced temp-file change watcher, conflict check, `edit_session.sync` / `discard` / `close`, `Query::EditSessions`, settings & snapshots.
- `crates/helm-api`: additive edit-session query, command, event, and settings snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: CLI `edit-sessions` management commands, desktop/TUI active edit-session banner/dialog for save-back & conflict prompts.
- Docs: update `docs/user-guide.md` and `docs/tc-migration.md`; new ADR amending ADR-0044 on archive.

## Decision record

- [ADR-0191: Track remote and archive edits as private sessions](../../../../docs/adr/0191-tracked-remote-and-archive-edit-sessions.md) (amends [ADR-0044](../../../../docs/adr/0044-external-editor-platform-port.md))

