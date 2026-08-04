## Why

Phase 2B-ii MVP exit still requires a Playwright smoke suite in CI against
the desktop shell. Session restore and overlays are done; `HELM_UI_AUTORUN`
already gates IPC/rows/R2 (ADR-0019), but the deferred interaction/presentation
gate against the real webview is still missing. Plain Playwright/CDP cannot
attach to Linux WebKitGTK, so this slice adds a thin real-webview bridge and
one Linux CI smoke.

## What Changes

- Add a feature-gated Playwright bridge on `helm-desktop` (off by default in
  interactive builds) so Playwright Test can drive the real WebKitGTK webview.
- Add stable presentation hooks (`data-testid` or equivalent) on dual panes and
  row lists for locators.
- Add one Playwright smoke: launch release/debug binary under `xvfb` on a
  fixture directory; assert both panes visible with ≥1 row; send one keyboard
  chord; assert a DOM change.
- Wire the smoke into Linux CI alongside (not replacing) the existing
  `HELM_UI_AUTORUN` acceptance run.
- Document local/CI run path in `docs/running-helm.md` and mark Playwright vs
  webview as in-stack in `docs/tech-stack.md`.
- **Not in this change:** macOS/Windows CI matrix, overlays/session-restore UI
  coverage, replacing autorun, frame-budget enforcement (R9).

## Capabilities

### New Capabilities

- `desktop-playwright`: Playwright Test harness + real-webview bridge contract,
  smoke scenario, Linux CI/`xvfb` product-loop evidence.

### Modified Capabilities

- `shell-acceptance`: MVP Playwright smoke is a required unattended gate on
  Linux CI; autorun remains complementary and unchanged in purpose.
- `desktop-shell`: stable presentation selectors for panes/rows; e2e bridge
  available only when the e2e build feature is enabled.

## Impact

- `apps/helm-desktop` — Cargo feature + bridge plugin wiring; frontend testids;
  Playwright config/spec under the desktop app tree
- `.github/workflows/ci.yml` — Linux Playwright smoke step (browsers/deps +
  xvfb)
- `docs/running-helm.md`, `docs/tech-stack.md` — run instructions; stack status
- OpenSpec: new `desktop-playwright`; deltas for `shell-acceptance` and
  `desktop-shell`
- No `helm-api` / core contract changes expected

## Decision record

- ADR-0055 — Desktop UI e2e is Playwright against the real webview via a feature-gated bridge
