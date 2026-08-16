## 1. Core durable hotlist

- [x] 1.1 Add RED/GREEN coverage for a versioned `HotlistStore`, then implement ordered validation, missing-file defaults, atomic reload-before-upsert, typed errors, exports, and the checked example without a new dependency.
- [x] 1.2 Add RED/GREEN workspace and dispatch coverage, then attach loaded stores transactionally, make `hotlist.add` durable-or-error without live-state drift, preserve `hotlist.go`, and map distinct hotlist failures through the snapshot-guarded API.

## 2. Interactive shell wiring

- [x] 2.1 Add a spawned-binary RED/GREEN test using two CLI processes, then implement `--hotlist-store`, `query hotlist`, exact formatting, and attach only in `run_workspace`.
- [x] 2.2 Add desktop shell/frontend RED/GREEN coverage, then resolve and attach `HELM_HOTLIST_FILE`, surface load failures through config diagnostics, and extend every desktop Rust/Playwright/perf store-isolation helper.
- [x] 2.3 Add TUI shell-state RED/GREEN coverage, then resolve and attach `HELM_HOTLIST_FILE`, retain a non-fatal diagnostic, and extend TUI store isolation without claiming a picker UI.

## 3. Restart proof and verification

- [x] 3.1 Add a real WebKit RED/GREEN product test that adds through the hotlist overlay, restarts the native desktop with the same isolated store, verifies the exact restored entry, and navigates through it.
- [x] 3.2 Update runtime/user docs and the checked environment example; run focused and full Rust/frontend tests, schema/type generation, formatting, Clippy, strict OpenSpec validation, spine/e2e checks, and diff hygiene with recorded evidence.
