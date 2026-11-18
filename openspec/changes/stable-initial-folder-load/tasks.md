## 1. Regression coverage

- [x] 1.1 Reproduce initial file-only painting in a rendered FilePanel test; verify the test fails before the fix.
- [x] 1.2 Cover initial-read count, filter independence, terminal clearing, complete cached refresh and interrupted-first-read refresh with deterministic core/API tests.

## 2. Implementation

- [x] 2.1 Add compatible initial-read metadata and regenerate API schema/bindings; verify API snapshots and compatibility tests.
- [x] 2.2 Gate initial desktop rows/scroll extent and show count/cancel; verify DOM transitions, cached refresh, Find and failure/cancellation tests.

## 3. Verification and finish

- [x] 3.1 Run affected Rust/frontend tests, formatting and Clippy, and record downstream CLI/TUI checks.
- [x] 3.2 Drive the feature through helm-cli and the existing native desktop harness; record product outcomes and limits.
- [x] 3.3 Build the updated desktop, update user-facing docs and evidence, and commit the coherent change; verification is recorded in the report before archival and ADR judgment.
