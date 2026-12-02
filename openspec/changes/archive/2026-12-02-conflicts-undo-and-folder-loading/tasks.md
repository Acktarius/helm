## 1. Conflict behavior

- [x] 1.1 Reproduce focus, Tab, Escape and source/chrome gaps with failing regression tests.
- [x] 1.2 Implement the modeless bounded conflict overlay, safe default, answer keys, Skip all, focus return and Operations Escape; verify queue DOM and layout checks.
- [x] 1.3 Add OverwriteOlder in the API/engine and every frontend, with fresh timestamp/type checks and journal-safe apply-to-all; verify FakeVfs cases and CLI file contents.

## 2. Undo and listing coherence

- [x] 2.1 Keep unsupported Windows inverse operations unavailable with concise reasons and no shell keyboard submission; verify status, DOM and native rename/trash behavior.
- [x] 2.2 Publish matching chrome and window source identities while retaining the same-source hot path; verify overtaken navigation and streaming tests.
- [x] 2.3 Measure native initial/open/refresh behavior on the large read-only source and record count, sorted reveal, bounded rows, breadcrumb coherence and cache conditions.
- [x] 2.4 Obtain a proven storage-cold S:/Archive baseline after restart or verified cache eviction and record enumeration versus UI timing; do not substitute a warm/process-cold run.

## 3. Delivery

- [x] 3.1 Run affected Rust/frontend tests, format/lint, API generation and native release builds; record exact results and downstream coverage.
- [x] 3.2 Complete CLI and native desktop product loops, retain receipts, update docs/specs, and commit the implementation.
- [x] 3.3 Once every acceptance check passes, archive the change, perform ADR judgment, and commit the archive.
- [x] 3.4 Follow up on F8 feedback: reproduce and fix arrow navigation between delete-confirmation actions; verify native Cancel/permanent/trash outcomes and update the desktop build.

## Product loop outcome

CLI and native Windows desktop loops passed on the final release builds. File
contents, zero unavailable-Undo submissions, retained folders and coherent
source/path observations are recorded in
[the report](../../../../docs/reports/ux-audit-2026-11-19-phase5/README.md) and its
structured e2e receipt. Native Undo setup uses the real shared Rename API; a
pre-existing inline-editor readiness case is recorded separately, not claimed
fixed. The first open after a verified full Windows guest restart measured
1,090.5 ms to backend completion, including enumeration, sorting and IPC, and
1,116.6 ms to sorted rows, a 26.1 ms DOM delay. The later warm opens and the
pre-click setup failure are recorded in the report. Main specs have been synced.

F8 follow-up: 67 focused tests and the updated native Windows build pass.
Actual arrow/Enter Cancel, permanent-delete and trash outcomes are recorded
in the report's delete-keyboard-result.json receipt. No headless contract
changed in this follow-up; shared deletion semantics remain in core.
