## 1. Continuous synchronization results
- [x] 1.1 Test and remove the default entry cutoff and add indexed filtered windows.
- [x] 1.2 Update the API snapshot, CLI and terminal consumers.
- [x] 1.3 Virtualize desktop sync and test keyboard, scrolling, filtering and review.
- [x] 1.4 Document and verify headless and native product behavior.

## Verification

- The core regression reproduced truncation before the change. With 125,001 FakeVfs entries on one side, the complete scan now returns its last path through All, Different and Issues. Explicit truncation still blocks unsafe changes.
- The CLI compared filtered and unfiltered previews on disk, verified identical plans and accepted a positive explicit limit above 125,000. The terminal test reached the last row, cycled filters and applied the reviewed plan.
- The desktop simulation covered one million results, bounded scroll heights and a delayed response racing a filter change.
- Windows WebView2 compared 514 real results at 1280×800 and 900×620. The list kept 96 rows mounted. Home, End, Page Down, a midpoint jump, global filters and approval after scrolling passed. The destination stayed absent until approval and the conflicting file stayed intact.
- The API snapshot, generated bindings, frontend build, type check and gated visual checks passed. The Linux WebKitGTK test was updated and discovered but not run. No macOS verification.
