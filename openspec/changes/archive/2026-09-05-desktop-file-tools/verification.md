# Verification

## Baseline before production changes

- Base product commit: `17044bd`; planning commit: `7d1b636`.
- Host: VMware (`systemd-detect-virt`), Linux, Node v22.18.0. This is not the benchmark reference machine.
- Built unchanged core/CLI with `CARGO_INCREMENTAL=0 cargo run --release -p helm-cli -- bench --entries 100000 --check`.
- Seven subsequent unchanged-binary runs of `target/release/helm-cli bench --entries 100000 --check`, strict multiplier 1:

| Metric | Minimum (ms) | Median (ms) | Existing strict budget (ms) |
| --- | ---: | ---: | ---: |
| Enumerate | 212.709 | 260.014 | 150 |
| Re-sort | 35.340 | 40.129 | 50 |
| Filter keystroke | 21.227 | 26.408 | 30 |

Enumeration already exceeds the strict reference-hardware budget on this guest. No budget or multiplier was changed. Use same-host before/after comparison and deterministic work guards; do not represent this baseline as a passing release performance gate.

## Implementation and final checks

### Pane details

Implementer recorded failing tests before parser/headers, icon controller, catalog and wiring implementation. The following final command passed 48 tests from the frontend directory:

```sh
npx vitest run src/panel/fileNameParts.test.ts src/panel/fileTypeIcons.test.ts src/panel/fileTypeIconCatalog.test.ts src/panel/sortHeaders.test.ts src/panel/sortHeaders.source.test.ts src/panel/FilePanel.fileDetails.source.test.ts src/panel/FilePanel.responsivePresentation.source.test.ts src/panel/FilePanel.dragDrop.source.test.ts src/panel/FilePanel.orchestration.test.ts src/panel/paneChromeController.test.ts
```

`npx tsc --noEmit`, `npx vite build`, Playwright test discovery, and `git diff --check` passed. Vite emits the deferred icon catalog as a separate 1.23 kB chunk (0.74 kB gzip). Independent reviewer `review_pane_details` approved the full frontend diff and directly checked bounded scheduling, stale/disposal handling, addressed sorting, exact-name selectors and shared CSS tracks. Native rendering and scrollbar/header alignment remain for the final product loop.

Coordinator also ran `CARGO_INCREMENTAL=0 cargo check -p helm-desktop` before core modifications; passed.

Native release build with `--features e2e-testing --release` passed. `HELM_DESKTOP_BIN=/home/irena/Projects/helm/target/release/helm-desktop npx playwright test -c e2e/playwright.config.ts e2e/live-pane-chrome.spec.ts` reached and passed the four-header, sort, navigation, filter and focus checks, then failed at line 247: its Locations selector still requests `li[role="option"]` while `LocationsOverlay.tsx` uses `li[role="button"]`. Both the stale selector and button markup exist at the base commit `17044bd`; this is an existing test-contract mismatch from the networking work. Correct that selector in final product-loop verification and rerun; this partial run is not a passing e2e result.

Direct native verification through the installed `PluginClient`/`TauriPage` and existing isolated desktop fixture helpers passed at 1280×800 and 800×600. Ext activation produced actual suffix order; `.bashrc`, `.config.json`, `archive.tar.gz`, and `folder.d` displayed correctly. A directory containing 408 entries rendered a bounded 98-row window, seven distinct fallback/type glyphs, and unchanged 22-pixel rows. Every row cell's left edge matched its header within one pixel, including the compact scrolling pane. The coordinator inspected both native screenshots (`/tmp/helm-pane-evidence/panes.png` and `compact-panes.png`); measurements are beside them as JSON. The compact run used the fixture process's own native X11 window resize, since webview-issued resize is not granted by the application ACL.

### Core file handoff

Independent review caught and required fixes for native ownership-marker reads during path conversion, an implicit cursor mismatch after a shorter replacement search, synchronous import planning, and unsafe downgrade interpretation of pending plans. Handoffs now use lexical provider projection; implicit find cursors match the displayed window while explicit invalid indexes refuse; imported requests prepare on bounded operation workers. Journal format 3 distinguishes pending preparation, retaining reads of versions 1 and 2 with a durable transition.

The coordinator verified compatibility with the actual pre-change release CLI: it created a format-2 journal with a successful real copy. The current debug CLI upgraded that journal and still reported the completed job and original content. The old binary then refused `invalid format transition 2 -> 3` with exit 1, leaving journal bytes unchanged. The scratch check initially expected different error wording; the refusal and side-effect assertions passed using the old binary's actual transition error.

Final review also found that appending after a discarded torn journal tail could hide the transition and new requests. Replay now tracks the valid byte boundary; open truncates discarded bytes and separates a complete final record lacking a newline before appending. The coordinator tested both cases with real current/old binaries: visible version-2/version-3 records, successful current reopen, and older-binary refusal. Independent reviewer `network_platform_plan` approved task 2.1 after all findings were fixed.

Focused final gates passed: 17 core interchange regressions, raw-name epoch accessor coverage, 3 VFS projection tests, 43 journal tests, and 2 real CLI interchange integration tests (copy/move bytes, exact export, persisted undo, malformed/stale refusal and conflict preservation). Refreshed TypeScript generation/typecheck, affected-crate Clippy, scoped final operation-engine Clippy, `cargo fmt --all --check`, and `git diff --check` passed. No new dependency was added.

### File information and applications

The coordinator checked an actual temporary GIO `.desktop` application using `%U` and a helper that records arguments. It reported `supports_files=false`, `supports_uris=true`, yet `AppInfo.launch` with a native `GFile` delivered the exact local path containing spaces, `&` and Unicode. The installed Firefox entry reports the same support flags. This exposed an overly restrictive file-only application filter; the implementation must admit URI-capable applications through GIO as well. No real browser was launched. The scratch check initially expected a file URI; GIO delivered the exact native path, which the corrected evidence check confirmed.

Task 3.1 is approved by independent reviewer `network_platform_plan`. The implementation admits URI-capable applications, charges suggestion errors separately from the escaped terminal-error reserve, and checks the macOS launch helper's exit without waiting for the launched application. The byte overflow was reproduced before its fix. Core integration tests also prove navigation during blocked metadata/launch, retained worker admission after repeated close/retry, full-channel closure, exact captured launch targets, remote metadata without content reads, and bounded paging/errors.

Final gates passed: 11 core file-tool tests, 7 platform file-tool tests, 2 real CLI metadata/argument/stdio-isolation tests, 14 session persistence tests, the complete API suite with an updated additive schema snapshot, scoped all-target Clippy for platform/core/API/CLI, desktop/TUI compilation, regenerated TypeScript typecheck, format and diff checks. macOS helper behavior is covered through command construction and helper-failure tests; no native Windows/macOS runtime verification is claimed.

### Native clipboard

The coordinator built the current frontend (`npm run build`) and e2e release shell, then ran `/tmp/helm-clipboard-proof.mjs` through the existing Tauri Playwright fixture with a separate real GTK clipboard peer. Keyboard Ctrl+C exported URI-list and GNOME copy data preserving a path containing spaces, `&` and Unicode. Ctrl+V produced matching destination bytes while preserving the copy source. A Helm-owned Cut moved the source and cleared its own clipboard after successful completion. A peer-owned Cut moved its source; repeated Paste returned the already-consumed job rather than creating another move. Replacing the clipboard with text before reconciliation preserved the replacement. Final proof returned `passed` (fixture `/tmp/helm-clipboard-proof-ENQN0U`). The first attempt embedded stale frontend assets; rebuilding both layers corrected the test setup before the passing runs.

Task 4.1 passed independent review by `network_platform_plan`. Review fixes preserve Windows HGLOBAL allocation padding, move Windows/macOS synchronous native work off the UI thread, retain consumed macOS offers instead of unsafe compare-then-clear, and coalesce reconciliation behind a retained admission permit. A blocked-work counter test proves repeated reconciliation requests do not create more workers. Final focused gates passed: 7 platform clipboard tests, 18 core interchange tests, 2 real CLI interchange tests, 204 frontend tests, typecheck, affected-package all-target Clippy, format/diff checks, and platform compilation for Windows and macOS. Additional scoped tests cover desktop bridge behavior, native GTK round trips, TUI Ctrl+C precedence, command handling, and deliberately updated registry/keymap snapshots. Native Windows/macOS runtime interoperability remains unverified on this Linux host.

### Remaining groups

The coordinator prepared `/tmp/helm-drag-proof.mjs` and `/tmp/helm-native-pointer.py` to drive real XTest gestures between Helm and the external GTK peer. Against the clipboard-only desktop build, drag-out produced no native drop, establishing the missing-interchange baseline. The script checks decoded path identity, destination bytes, source preservation, internal Shift-move and cancellation; it does not substitute DOM drag events for native delivery.

The native loop verified drag-out to the GTK peer, exact incoming file copies (also with Shift held), and ordinary internal copies after fixing duplicate GTK URI target registration. It also exposed WebKit input differences: Shift from mouse-down suppresses HTML `dragstart`, and after native delivery the next gesture can have `mousedown` without `pointerdown`. These traces drive the mouse-threshold implementation; the complete successive-gesture test must pass before task 4.2 is checked off. Review additionally requires bypassing Tauri's built-in Windows/macOS path probing and raw drop emission, and bounding escaped event bytes before IPC.

The temporary external GTK peer (`/tmp/helm-native-peer.py`) passed startup/geometry/shutdown and a real XTest-driven native drag between its source and drop target. The received URI decoded to the exact fixture path containing spaces, `&` and Unicode. This validates the existing machine's native test facilities, not Helm's drag implementation. Clipboard commands are available in the same peer for subsequent integration checks.

The existing UI autorun performance command (`node apps/helm-desktop/frontend/scripts/check-perf-baseline.mjs --report-from-autorun`) failed before viewer checks: zero instrumented rows and frames, plus roundtrip p95 5.000000000003638 ms. Native pane rendering is independently verified above. Inspection found a likely existing registration race: `registerPanel` discards calls until instrumentation is enabled, but panels register only at mount, while `main.tsx` enables instrumentation after the asynchronous autorun query. Both behaviors predate this change. Reproduce deterministically and correct the harness in final verification; do not weaken assertions or claim this run passed.

Pending. Record executed commands, meaningful file side effects, native evidence, and remaining platform limitations here before completing the change.
