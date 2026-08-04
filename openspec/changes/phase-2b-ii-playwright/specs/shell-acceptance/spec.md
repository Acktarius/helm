## ADDED Requirements

### Requirement: Playwright smoke is an MVP acceptance gate on Linux

In addition to autorun modes, the shell acceptance surface SHALL include a
Playwright smoke against the real desktop webview on Linux CI: dual panes
visible with rows, plus one keyboard chord with an observable UI effect. The
smoke MUST fail on attach timeout, missing frontend assets, or empty panes.

#### Scenario: Playwright smoke completes unattended

- **WHEN** the Linux CI (or change e2e) Playwright smoke runs under `xvfb`
- **THEN** it attaches, asserts panes and rows, exercises one chord, and
  exits non-zero on failure without human input

#### Scenario: Autorun is not removed

- **WHEN** Playwright smoke is added
- **THEN** existing `HELM_UI_AUTORUN` structural acceptance remains a separate
  required gate
