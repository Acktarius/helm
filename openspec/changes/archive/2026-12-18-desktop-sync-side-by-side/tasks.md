## 1. Desktop sync
- [x] 1.1 Test and render paired observations, inline direction controls and conflict details.
- [x] 1.2 Integrate scan options, bounded navigation, safety states and full-plan review.
- [x] 1.3 Document the workflow and verify desktop and CLI file effects.

## Verification

The Windows WebView2 test used isolated folders with 39 results. At 1280×800 and 900×620 the two file cells aligned, the long suffix remained visible and controls fit. The test jumped to page 2 and back, reversed a direction, checked keyboard focus and the newer-file warning, compared by content and skipped a file. The destination was absent before approval. After approval the expected bytes arrived and skipped files stayed unchanged.

The CLI directory_sync_product_loop suite passed on Windows, including stale and partial scan refusal. The frontend comparison tests, type check, build and gated visual checks passed. The Linux WebKitGTK test was updated but not run on this Windows host. No macOS run.
