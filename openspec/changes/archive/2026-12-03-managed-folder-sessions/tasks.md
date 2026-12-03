## 1. Profiles

- [x] 1.1 Test and implement the profile loader: replacement by id, unknown keys, unknown placeholders, root escapes, reserved variables.
- [x] 1.2 Write the bundled profiles and test each loads and expands.

## 2. Sessions

- [x] 2.1 Test and implement session allocation: distinct folders for concurrent sessions, lease with session id and process identity.
- [x] 2.2 Test and implement shell output for pwsh, bash, zsh, fish, cmd and json, including paths with spaces and quotes.
  Windows ran the exported assignments in Git Bash, Windows PowerShell and cmd. Core fixtures covered Zsh and Fish quoting. The CLI product loop verified JSON output.
- [x] 2.3 Test per-worktree target folders: two worktrees of one repository get different `CARGO_TARGET_DIR` values.
- [x] 2.4 Implement `close`; add API commands and update snapshots.
- [x] 2.5 Test and implement `profiles list|enable|disable` with `--json`, `--dry-run` and detection marks.

## 3. Product loop

- [x] 3.1 Through `helm-cli`, start two sessions at once with the cargo profile active for two worktrees; assert distinct session folders, distinct target folders, leases present, and the report lists both as open; close one and assert `ended` is set.
  Windows product loop passed. Two real Git worktrees received distinct session and Cargo target paths, and a dry run for the first worktree returned the same target path. Both folder notes recorded process identity. The report listed both sessions as open, then showed the first end time. Closing again by path preserved that time and the lease extension.
- [x] 3.2 Ship shell, direnv and agent hook snippets and the `AGENTS.md` block in docs.
