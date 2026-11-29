## 1. Hashing primitives and checksum engine jobs

- [ ] 1.1 Add/verify pure-Rust streaming `CRC32`, `MD5`, and `SHA-256` dependencies against `docs/tech-stack.md` and implement manifest formatters/parsers (`.sfv`, `.md5`, `.sha256`) with strict path containment; verify unit tests cover CRLF, comments, binary markers, and traversal rejection.
- [ ] 1.2 Implement `JobRequest::CreateChecksum` and `JobRequest::VerifyChecksum` in `helm-ops` with byte progress, cancellation, `ConflictPolicy`, and undo receipt rules; verify with `cargo test -p helm-ops` using `FakeVfs`.

## 2. Duplicate file finder in `helm-core`

- [ ] 2.1 Implement three-stage duplicate discovery (size → 64 KiB head/tail hash → full streaming SHA-256) inside `FindSession` with cancellation and work-counting regression tests asserting unique-size files record zero byte reads in `FakeVfs`.
- [ ] 2.2 Implement `select.duplicates_keep_oldest`, `select.duplicates_keep_newest`, and `select.duplicates_keep_first` plus `file.checksum_create` and `file.checksum_verify` in `helm-core`, updating `helm-api` and registry snapshots; verify `cargo test -p helm-api` and `cargo test -p helm-core`.

## 3. CLI, Desktop, TUI, and docs

- [ ] 3.1 Add `helm-cli find --duplicates`, `helm-cli checksum create`, and `helm-cli checksum verify` with JSON output; verify headless product-loop tests in `cargo test -p helm-cli`.
- [ ] 3.2 Regenerate desktop API types and add Find duplicate-search options, grouped duplicate row styling/selection actions, and Checksum Create/Verify dialogs in `apps/helm-desktop`; verify Vitest tests, contrast gate, row-motion gate, and `vite build`.
- [ ] 3.3 Add TUI Find duplicate controls and Checksum create/verify dialogs; verify `cargo test -p helm-tui`.
- [ ] 3.4 Update `docs/user-guide.md` and `docs/roadmap.md` (R8); verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
