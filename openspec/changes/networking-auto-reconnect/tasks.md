## 1. Decision and contract

- [x] 1.1 Record the reconnect-before-restore and reserved SFTP namespace decision in an ADR, then update networking/session documentation.
- [x] 1.2 Add contract tests for bounded secret-free startup reports and provider-safe remote fallback behavior.

## 2. Core startup and restore

- [x] 2.1 Add test-first mutating session restore on an already-configured Workspace, preserving every existing local restore rule.
- [x] 2.2 Add test-first remote namespace validation so a missing SFTP mount cannot fall through to a same-shaped local path.
- [x] 2.3 Add test-first staged auto-reconnect-before-restore orchestration and aggregate reconnect/tab fallback reports.

## 3. Product consumers

- [x] 3.1 Reorder `helm-cli workspace` startup, print failures to stderr, and prove successful remote tab restore through the real SFTP fixture.
- [x] 3.2 Reorder desktop ShellState startup and forward connection/remote-restore reasons through bridge-local diagnostics.
- [x] 3.3 Extend frontend diagnostics tests and presentation for the new Connections reason.

## 4. Product loop and verification

- [x] 4.1 Add a fixture-backed headless product loop covering successful reconnect plus visible failure and local-collision refusal.
- [x] 4.2 Run scoped and full verification, independent review, archive/ADR reconciliation, and mark the networking plan complete.
