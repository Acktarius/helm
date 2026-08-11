# desktop-playwright Specification

## Purpose
Linux Playwright smoke against the real `helm-desktop` webview via a
feature-gated bridge — complementary to `HELM_UI_AUTORUN`, presentation-only.
## Requirements
### Requirement: Playwright drives the real desktop webview on Linux

The desktop Playwright harness SHALL attach to a real `helm-desktop` process
webview (not a mocked browser-only frontend) when the e2e build feature is
enabled, using a bridge suitable for Linux WebKitGTK.

#### Scenario: Smoke attaches to the running shell

- **WHEN** CI or the change e2e script starts `helm-desktop` built with the
  e2e feature under `xvfb` on a fixture directory
- **THEN** Playwright connects through the bridge and can query the webview
  DOM within a bounded timeout

#### Scenario: Interactive builds omit the bridge

- **WHEN** `helm-desktop` is built without the e2e feature
- **THEN** the Playwright bridge is not active and normal interactive use is
  unchanged

### Requirement: Thin smoke asserts panes, rows, and one key chord

The Playwright suite SHALL include a smoke that fails unless both panes are
visible with at least one row each and one keyboard chord produces an
observable DOM change (active pane or cursor). Assertions MUST be
presentation-only.

#### Scenario: Dual panes with rows pass

- **WHEN** the smoke runs against a fixture directory that lists entries
- **THEN** left and right pane hooks are visible and each shows ≥1 row

#### Scenario: One chord updates the UI

- **WHEN** the smoke sends one navigation or focus chord (Tab or Enter)
- **THEN** the DOM reflects the change and the smoke exits zero only then

#### Scenario: Empty or placeholder UI fails

- **WHEN** the webview shows the missing-frontend placeholder or no pane rows
- **THEN** the smoke fails rather than reporting success

### Requirement: Linux CI runs the Playwright smoke

Linux CI SHALL run the Playwright smoke unattended under `xvfb` on every
push path that already builds the desktop shell. The suite is complementary
to `HELM_UI_AUTORUN` and MUST NOT replace it.

#### Scenario: CI smoke is a gate

- **WHEN** the Linux desktop CI job runs
- **THEN** a failing Playwright smoke fails the job

#### Scenario: Autorun remains

- **WHEN** the same CI configuration is inspected
- **THEN** the existing `HELM_UI_AUTORUN` acceptance step is still present

### Requirement: Playwright covers real pointer and splitter interactions
The Linux real-webview suite SHALL drive row modifier clicks, background-tab activation, tab close propagation, pointer splitter drag, and keyboard splitter resize against a running desktop process. Tests SHALL assert core or persisted state for domain claims and DOM geometry/accessibility for presentation claims.

#### Scenario: Modifier clicks reach core state
- **WHEN** Playwright Ctrl-clicks and Shift-clicks fixture rows
- **THEN** a fresh core query reports the expected cursor and selected rows

#### Scenario: Tab close remains independent
- **WHEN** Playwright closes a background tab
- **THEN** the tab disappears while the prior active tab and pane remain active

#### Scenario: Splitter supports pointer and keyboard
- **WHEN** Playwright drags the separator and then resizes it with the keyboard
- **THEN** pane geometry and the separator's accessible current value change within bounds

