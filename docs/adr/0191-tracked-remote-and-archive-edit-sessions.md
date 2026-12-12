# 0191. Track remote and archive edits as private sessions

- **Status**: Accepted
- **Date**: 2026-12-11
- **Area**: helm-platform / helm-core / helm-ops
- **Amends**: [ADR-0044](0044-external-editor-platform-port.md)
- **Related**: `openspec/changes/archive/2026-12-12-remote-and-archive-external-edit/`

## Context

ADR-0044 opens local OS paths in an external editor and refuses non-local
paths. For writable SFTP and archive files, users need to edit and save back
without manually copying files or silently replacing someone else's changes.

## Decision

- Keep the detached editor port and open local files directly. For a non-local
  regular file, require a provider that supports writes and atomic publication,
  such as writable SFTP, ZIP, TAR, or TAR.GZ. Directories and read-only
  providers, including `.7z`, `.rar`, and read-only remotes, still return
  `EditorPathUnsupported` with an action hint.
- Open a tracked copy in a private per-session directory under
  `<data_dir>/edit-sessions` by default (or under `edit-sessions` beside a
  custom settings or workspace session store).
  `helm-platform` restricts directories and files to the current user
  (`0700`/`0600` on Unix, a protected single-user DACL on Windows). A manifest
  records the source and baseline hash. On workspace startup, sweep unchanged
  orphan copies and surface dirty copies for recovery without writing them back.
- Watch the copy's parent directory and compare its SHA-256 content hash with
  the last synchronized hash. This catches editors' atomic rename-saves without
  waiting for editor exit. Core owns the session so every frontend sees the
  same states and actions.
- Queue an immutable snapshot of the saved copy with
  `helm-ops`'s `JobRequest::PublishLocalFile`. Unless the user explicitly
  forces an overwrite, the job stages the replacement and checks
  `expected_source_sha256` immediately before finishing the provider's
  `atomic_publish` write. A mismatch abandons publication and preserves the
  local copy. The final check catches changes made after queueing or during
  staging. The provider publishes atomically but need not compare the source
  and replace it in one step, so a change after the final check can still race
  with publication.
- Default `tools.remote_edit_sync_mode` to `prompt`. `auto` opts into write-back
  when the source matches; a detected conflict still needs explicit approval.
  `tools.remote_edit_max_bytes` caps each file at 64 MiB by default.

## Alternatives considered

- **Untracked temp copy or manual round trip** — leaves save-back and crash
  recovery to the user and gives Helm no reliable baseline for conflict checks.
- **Sync on editor exit** — detached launchers may exit before the editing
  window closes, and users may save many times in one editor session.
- **Check only before queueing** — misses edits made during the queue delay
  or while the replacement is being staged.

## Consequences

- Desktop, terminal, and CLI share save-back, conflict, and recovery behavior.
- Private copies and their manifests need disk space until closed or swept.
  Conflict checks reread the source, and archive edits may rewrite the archive.
  Prompt mode avoids that cost on every autosave.
