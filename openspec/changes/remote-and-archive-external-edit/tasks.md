## 1. Platform private temp storage

- [x] 1.1 Add private per-session temp directory creation (`0700`/`0600` Unix, user-only DACL Windows) and startup orphan scanner in `helm-platform`; verify unit tests confirm restrictive permissions and clean/dirty classification.

## 2. Core EditSession manager and API

- [x] 2.1 Add `tools.remote_edit_sync_mode` and `tools.remote_edit_max_bytes` to `helm-core` settings and `helm-api`, updating snapshots; verify `cargo test -p helm-api` and `cargo test -p helm-core settings`.
- [x] 2.2 Implement `EditSessionManager` in `helm-core` (materialize with size guard, editor-safe directory watch + SHA-256 change detection, remote/archive conflict check, `helm-ops` write-back, session reuse, safe close/discard) and wire `file.edit` for writable non-local targets; verify with `FakeVfs` (non-OS-path writable & read-only) + `FakeEditor` tests covering normal save, rename-save, remote conflict, offline failure, and read-only refusal.
- [x] 2.3 Register `edit_session.sync`, `edit_session.discard`, `edit_session.close`, and `Query::EditSessions`; update registry & API snapshots and verify `cargo test -p helm-core`.

## 3. CLI, Desktop, TUI, and docs

- [x] 3.1 Add `helm-cli` workspace edit-session listing and sync/discard/close commands and end-to-end integration tests over a writable `.zip` archive and SFTP fixture; verify `cargo test -p helm-cli`.
- [x] 3.2 Regenerate desktop API types and add active edit-session status indicator, save-back / conflict confirmation dialog, and Settings → Tools controls in `apps/helm-desktop`; verify Vitest tests, contrast gate, and `vite build`.
- [x] 3.3 Add TUI edit-session indicator and prompt for modified/conflicted remote edits; verify `cargo test -p helm-tui`.
- [x] 3.4 Update `docs/user-guide.md` and `docs/tc-migration.md`, draft ADR amending ADR-0044 on archive, and verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
