## ADDED Requirements

### Requirement: Panes expose stable presentation hooks for e2e

The desktop frontend SHALL expose stable presentation selectors (for example
`data-testid`) on the left pane, right pane, and each pane's row list so
Playwright locators do not depend on volatile CSS class names alone.

#### Scenario: Smoke can locate both panes and rows

- **WHEN** the shell has rendered a listing in both panes
- **THEN** e2e locators can resolve left pane, right pane, and at least one
  row element in each via the stable hooks

### Requirement: E2E webview bridge is feature-gated

The shell SHALL offer a Playwright real-webview bridge only when built with
an explicit e2e Cargo feature. Default interactive and release builds without
that feature MUST NOT enable the bridge.

#### Scenario: Default build has no e2e bridge

- **WHEN** `helm-desktop` is built with default features
- **THEN** the e2e bridge is inactive

#### Scenario: E2E feature enables the bridge

- **WHEN** `helm-desktop` is built with the e2e feature enabled
- **THEN** the bridge is available for Playwright to attach during smoke
