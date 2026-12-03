## 1. Profiles

- [ ] 1.1 Test and implement the profile loader: replacement by id, unknown keys, unknown placeholders, root escapes, reserved variables.
- [ ] 1.2 Write the bundled profiles and test each loads and expands.

## 2. Sessions

- [ ] 2.1 Test and implement session allocation: distinct folders for concurrent sessions, lease with session id and process identity.
- [ ] 2.2 Test and implement shell output for pwsh, bash, zsh, fish, cmd and json, including paths with spaces and quotes.
- [ ] 2.3 Test per-worktree target folders: two worktrees of one repository get different `CARGO_TARGET_DIR` values.
- [ ] 2.4 Implement `close`; add API commands and update snapshots.
- [ ] 2.5 Test and implement `profiles list|enable|disable` with `--json`, `--dry-run` and detection marks.

## 3. Product loop

- [ ] 3.1 Through `helm-cli`, start two sessions at once with the cargo profile active for two worktrees; assert distinct session folders, distinct target folders, leases present, and the report lists both as open; close one and assert `ended` is set.
- [ ] 3.2 Ship shell, direnv and agent hook snippets and the `AGENTS.md` block in docs.
