## Context

See `proposal.md` — Why. ADR-0044 intentionally deferred non-local `file.edit` so the initial F4 feature stayed simple and never silently dropped edits into an untracked `/tmp` file. Now that Helm has stable SFTP writes (ADR-0035), writable archive atomic publish (`archive-provider`), and smart F4 editor resolution + per-extension rules, we can support remote and archive editing safely with explicit session tracking.

## Goals / Non-Goals

**Goals:**
- Guarantee user edits to a remote or archive file are never silently lost or silently clobbered by concurrent remote modifications.
- Keep temp copies private (user-only permissions) and bounded by a sensible size cap so pressing `F4` on a 4 GiB remote ISO fails fast instead of filling `/tmp`.
- Route every write-back through `helm-ops` and `VfsProvider::atomic_publish` so remote reconnects, progress, and failure handling reuse the existing engine.

**Non-Goals:**
- Waiting synchronously for the external editor process to exit (modern editors like VS Code, Cursor, and Notepad++ reuse an existing window and return immediately from the spawned launcher process).
- Editing files inside read-only archives (`.7z`, `.rar`) — those stay refused with a clear "read-only archive; copy out first" message.
- Multi-file remote project workspaces or live bidirectional remote sync.

## Decisions

1. **File-modification watching instead of waiting on editor exit.**
   - *Rationale:* Editors like `code`, `cursor`, and `notepad++` exit the launcher process immediately after handing the file to an existing GUI instance. Watching the temp file's content hash (triggered by OS notify + fallback poll) works reliably across every editor on Windows, macOS, and Linux, and supports repeated saves in one editing session.

2. **Content-hash + source-snapshot conflict detection before write-back.**
   - *Rationale:* On materialize, core stores `(base_sha256, base_source_size, base_source_mtime)`. Before uploading a modified temp file, core re-stats the remote/archive source (and verifies hash if ambiguous). If the remote source changed since download, auto-sync pauses and marks the session `Conflict`, requiring explicit user choice (`OverwriteRemote`, `SaveAs`, or `Discard`).

3. **Private per-session temp directory with strict permissions and size cap.**
   - *Rationale:* Remote config files often contain secrets (`.env`, `nginx.conf`, keys). Temp files live under Helm's user-private runtime/cache dir (`0700` dir / `0600` file on Unix; user-only DACL under `%LOCALAPPDATA%\Helm\edit-sessions` on Windows) using an opaque session subdirectory + original filename (so editor syntax highlighting and per-extension F4 rules still recognize the extension!). Default `tools.remote_edit_max_bytes` = 64 MiB (configurable) prevents accidental multi-GB temp downloads.

4. **Re-opening an already-tracked source reuses its active `EditSession`.**
   - *Rationale:* Pressing `F4` twice on the same remote file focuses/opens the same temp file instead of creating two divergent temp copies that overwrite each other.

5. **Safe shutdown behavior.**
   - *Rationale:* If un-uploaded local modifications exist when the workspace closes, desktop/TUI warn the user (Sync / Discard / Keep temp); clean sessions delete their temp files immediately. Unreferenced clean temp dirs from crashed runs are swept on next startup, while dirty crash leftovers are surfaced for recovery rather than silently deleted.

## Risks / Trade-offs

- [Editors that perform atomic save via write-temp-and-rename change the temp file's inode] → Watch the session's private parent directory for renames/writes to the target filename rather than watching a single file handle, and compare SHA-256 against `last_synced_sha256` to ignore spurious touches.
- [SFTP connection drops while user is editing for 30 minutes] → Write-back runs through `helm-ops` + SFTP reconnect (ADR-0036); if offline, the session enters `SyncFailed` while preserving the local temp file so the user can retry once reconnected.
- [Archive re-pack rewrites the whole `.zip` on each save] → Default `tools.remote_edit_sync_mode = "prompt"` avoids thrashing large archives on every `Ctrl+S` autosave while still letting users opt into `"auto"` if desired.
