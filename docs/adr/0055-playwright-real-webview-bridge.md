# 0055. Desktop UI e2e is Playwright against the real webview via a feature-gated bridge

- **Status**: Accepted
- **Date**: 2026-08-04
- **Area**: apps/helm-desktop / CI, testing policy
- **Related**: openspec/changes/archive/2026-08-04-phase-2b-ii-playwright/, ADR-0019, ADR-0017

## Context

Phase 2B-ii MVP exit requires a Playwright smoke suite in CI. ADR-0019 already
gates window/IPC/rows/R2 via `HELM_UI_AUTORUN`. Plain Playwright/CDP cannot
attach to Linux WebKitGTK. The alternatives were: official WebdriverIO + Tauri
WebDriver (rename away from “Playwright”), browser-only Playwright with mocked
IPC (misses the ADR-0019 invisible class for this gate), or Playwright plus a
real-webview socket/plugin bridge.

## Decision

Ship a **thin Linux Playwright smoke** that drives the **real** `helm-desktop`
webview through a **default-off** Cargo feature (`e2e-testing`) wiring
`tauri-plugin-playwright` (socket `/tmp/helm-playwright.sock`). Assert dual
panes with rows and one keyboard chord only — presentation, not product logic.
Keep `HELM_UI_AUTORUN` as a complementary gate. Interactive/release builds
without the feature MUST NOT enable the bridge.

## Alternatives considered

- **WebdriverIO + tauri-driver / embedded WebDriver** — official Tauri path;
  rejected for this slice to keep the MVP “Playwright” wording and one runner
  stack; revisit if the bridge proves unreliable.
- **Playwright browser-only with mocked Tauri IPC** — rejected: does not see
  capabilities/IPC/webview failures that ADR-0019 targets for a GUI gate.
- **Expand autorun only** — rejected: would not satisfy the Playwright exit
  criterion and would not exercise DOM locators the way a CI smoke should.

## Consequences

### Positive

- MVP Playwright exit criterion met with a real WebKitGTK window on Linux CI.
- Bridge stays out of normal interactive builds (feature + generated capability).
- Autorun remains the structural/IPC/R2 proof; smoke stays thin.

### Negative

- Depends on a community bridge plugin; version-pin and monitor attach flakes.
- `withGlobalTauri: true` required for the plugin IPC path on all builds.
- macOS/Windows Playwright CI deferred.

### Neutral

- Stable `data-testid` hooks on panes/rows are presentation conventions for e2e.

## References

- Archive: `openspec/changes/archive/2026-08-04-phase-2b-ii-playwright/`
- Specs: `openspec/specs/desktop-playwright/`, `desktop-shell`, `shell-acceptance`
- Run: `apps/helm-desktop/frontend/e2e/README.md`, `docs/running-helm.md`
