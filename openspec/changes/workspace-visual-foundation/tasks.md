## 1. Prerequisites and measured reference

- [x] 1.1 Confirm themed-file-icons has completed its remaining verification/ADR/archive work; read its promoted specs and reconcile any changed dependency requirements before editing.
- [x] 1.2 Verify the three PNG hashes and create reference-manifest.json with client crop, uniform scale/DPR, environment, region bounds, text metrics and palette samples for every region in VISUAL-CONTRACT.md.
- [x] 1.3 Render a row/control proof through the current desktop harness and reconcile image geometry with 18/22/26px density. If scale or contrast conflicts remain, present measured alternatives and record the user's resolution before changing the affected contract.

## 2. Deterministic visual comparison

- [ ] 2.1 Extend existing e2e fixtures/capture helpers for the reference project/backup data and state; pin sort, time, locale, font/icon theme, split, density and size. Verify captures come from the exact current instrumented binary.
- [ ] 2.2 Add region capture/comparison and environment reporting using existing tooling; save crops, overlays/differences and geometry/contrast output. Prove an intentionally shifted region is rejected so comparison cannot pass vacuously.
- [ ] 2.3 Record baseline captures of the current product and the reference measurement proof; label them diagnostic, not accepted redesign goldens. Identify any unsupported native capture requirement before adding infrastructure.

## 3. Shared implementation

- [ ] 3.1 Implement measured Daylight/Night surface, text, selection, cursor, border and control roles in the existing token system. Preserve IDs/defaults/theme cycle and explicit/system parity; add tests for changed logic and contrast/state pairs.
- [ ] 3.2 Apply the reference typography, compact control shape and icon-box rules to shared presentation pieces without changing final pane/shell structure or introducing row motion.
- [ ] 3.3 Reconcile desktop-theming's icon/density rules with the completed native-icon work; verify colored artwork, bundled fallback, independent 12/14/20px icons and user-approved 27/33/39px rows.
- [ ] 3.4 Update TUI Night truecolor mapping from finalized desktop role values and test equivalence plus unchanged named-color/System fallback.

## 4. Verification and handoff

- [ ] 4.1 Run frontend npm test and npm run build in apps/helm-desktop/frontend; run cargo test -p helm-tui, cargo clippy -p helm-tui --all-targets -- -D warnings, and cargo fmt --check for changed Rust.
- [ ] 4.2 Use the existing real-webview identity/config keyboard tests and a headless settings round trip; assert persisted IDs and actual applied appearance, not only printed output. Inspect representative unrelated overlays for shared-style regressions.
- [ ] 4.3 Save foundation region evidence in design/workspace-refresh/evidence/workspace-visual-foundation; record actual e2e outcomes and platform limits, fix visual mismatches, and document measured output for dependent changes.
- [ ] 4.4 Record the ADR amending ADR-0072 and update identity/user/developer references; review, fix findings, commit, then archive only when this change's tasks and gates pass, including archive-to-adr judgment.

## Implementation checkpoint — 2026-09-06

Started source measurement and real-webview investigation. The partial
[manifest](../../../design/workspace-refresh/reference-manifest.json) and
[comparison report](../../../design/workspace-refresh/evidence/workspace-visual-foundation/comparison.md)
record immutable hashes, source-region measurements, native baselines and a
temporary 22/33px row-spacing proof. Task 1.3 is complete: the user has resolved both measured conflicts.

The approved images have inconsistent row pitches across panes and the Settings
sample. The user approved 27/33/39px density normalization and the minimum Daylight brass
contrast correction. VISUAL-CONTRACT.md records the exact decisions. No production styles,
density settings, or reference images have been changed.

The prerequisite `themed-file-icons` is complete: archived 2026-09-06 as
`openspec/changes/archive/2026-09-06-themed-file-icons/` with ADR-0098 accepted,
its idle-query gate passing natively after the acceptance probe phase
synchronization. Its promoted specs (`openspec/specs/file-type-icons/`,
`shell-acceptance`, and updated `desktop-config-ui`/`file-panel`/
`settings-store`) confirm the name-derived per-type contract, bounded caches,
bundled fallback, and independent 12/14/20px icon size this change consumes.
The pre-existing desktop frame-baseline failure on this host is tracked as
forge finding F116 and is not part of this change.
