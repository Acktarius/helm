## Context

MVP-PLAN Phase 2B-ii exit requires a Playwright smoke suite in CI. Desktop
already ships `HELM_UI_AUTORUN` acceptance (ADR-0019) for window/IPC/rows/R2.
Overlays and session restore are archived. Standard Playwright/CDP cannot
attach to Linux WebKitGTK; a bridge (or WDIO) is required for a real-webview
smoke. Brainstorm locked: thin smoke; Linux-only CI; Playwright + real-webview
bridge (not WDIO rename, not browser-only mock).

## Goals / Non-Goals

**Goals:**

- One Playwright smoke against the real `helm-desktop` webview under `xvfb`.
- Assert dual panes visible, ≥1 row each, one keyboard chord updates the DOM.
- Linux CI gate complementary to autorun; product-loop evidence via `e2e.json`.
- Bridge only in e2e/feature builds; interactive defaults stay clean.

**Non-Goals:**

- macOS/Windows Playwright CI; overlays/session-restore UI scenarios;
  replacing autorun; R9 frame-budget enforcement; core/API contract changes.

## Decisions

1. **Playwright Test + real-webview bridge** — keep the MVP “Playwright”
   wording and exercise WebKitGTK. Prefer a maintained socket/plugin bridge
   (e.g. community `tauri-plugin-playwright` or equivalent) behind a Cargo
   feature such as `e2e-testing`. Rejected: WDIO-only (official but renames
   the exit criterion); browser-only mocked IPC (misses ADR-0019 class for
   this gate).

2. **Thin smoke only** — panes + rows + one key (Tab or Enter). Domain proof
   stays in autorun / `helm-cli`. Presentation assertions only.

3. **Stable `data-testid` hooks** — left/right pane roots and row lists.
   Presentation-only; no product logic in selectors.

4. **CI placement** — Linux job that already builds desktop + runs xvfb
   acceptance: add Playwright browser install + smoke after (or beside)
   autorun. Same WebKitGTK / `WEBKIT_DISABLE_DMABUF_RENDERER` environment.

5. **Product loop** — scripted: build with e2e feature → start binary on
   fixture → Playwright smoke → non-zero on fail. Recorded in change
   `e2e.json`; `forge e2e run` is the gate.

6. **Capability split** — new `desktop-playwright` owns harness/smoke/CI
   contract; `shell-acceptance` requires the smoke as an MVP gate;
   `desktop-shell` requires selectors + feature-gated bridge.

## Risks / Trade-offs

- [Risk] Bridge plugin immature / breaks on WebKitGTK → Mitigation: spike
  in first implement task; if blocked, fall back to WDIO and document rename
  in design + ADR (operator decision), do not silently ship browser-only.
- [Risk] Attach hang in CI → Mitigation: hard timeouts; fail with attach
  diagnostics; watchdog pattern from autorun.
- [Risk] Placeholder `frontend/dist` false green → Mitigation: smoke must
  assert real pane testids / row content, not merely “window exists”.
- [Risk] Feature flag left on in release → Mitigation: default-off feature;
  CI and e2e script pass `--features e2e-testing` explicitly.
- [Trade-off] Community bridge vs official WDIO — choose Playwright fidelity
  over Tauri’s documented path for this slice.

## Migration Plan

- Additive: no user data migration.
- Rollback: remove CI step + feature; interactive builds unchanged.

## Open Questions

- Exact bridge crate/version — resolve in the first implement spike; pin in
  Cargo.toml / package.json once proven under xvfb on the CI image.
