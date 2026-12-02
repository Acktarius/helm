## 1. VFS attribute mutation

- [x] 1.1 Add `SetAttributesRequest`, capability flags, and `VfsProvider::set_attributes` to `helm-vfs` (`LocalProvider` Windows/Unix, `SftpProvider`, `FakeVfs`, archive `Unsupported`) plus provider conformance tests; verify `cargo test -p helm-vfs`.

## 2. Operation engine (`helm-ops`)

- [x] 2.1 Implement `JobRequest::ChangeAttributes` (tri-state patch, optional recursion, cancellation, undo barrier) and verify with `FakeVfs` tests in `cargo test -p helm-ops`.
- [x] 2.2 Implement `JobRequest::SplitFile` and `JobRequest::CombineFiles` (part-count guard, `.crc`/`.sha256` manifests, streaming atomic publish, undo receipts) and verify round-trip, corrupt-part refusal, and cancellation in `cargo test -p helm-ops`.

## 3. Core, API, and CLI

- [x] 3.1 Register `file.change_attributes`, `file.split`, and `file.combine` in `helm-core`, update `helm-api` and registry snapshots; verify `cargo test -p helm-api` and `cargo test -p helm-core`.
- [x] 3.2 Add `helm-cli attributes`, `helm-cli split`, and `helm-cli combine` with headless integration tests in `cargo test -p helm-cli`.

## 4. Desktop, TUI, and docs

- [x] 4.1 Regenerate desktop API types and build Change Attributes, Split File, and Combine Files dialogs in `apps/helm-desktop`; verify Vitest tests, contrast gate, and `vite build`.
- [x] 4.2 Add TUI Change Attributes and Split/Combine dialogs; verify `cargo test -p helm-tui`.
- [x] 4.3 Update `docs/user-guide.md` and `docs/tc-migration.md`; verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
