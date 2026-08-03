## ADDED Requirements

### Requirement: Shell surfaces render designed empty and failure states

Shell-level surfaces SHALL render designed states through the shared
empty-state pattern (icon, one-line title, one-line hint) instead of
placeholder one-liners: workspace load failure (actionable, not a bare
"opening…" forever or a raw error dump), the error boundary (styled, with
the error message), a pane with no active tab, and the empty job panel.

#### Scenario: Workspace load failure is actionable

- **WHEN** the initial workspace query fails
- **THEN** the shell shows a styled failure state naming the error, not an
  endless "opening…" or an unstyled `<pre>`

#### Scenario: Error boundary is styled

- **WHEN** a rendering error reaches the ErrorBoundary
- **THEN** the fallback is a designed state carrying the error message

#### Scenario: Empty job panel teaches

- **WHEN** the job panel opens with no jobs
- **THEN** it says the queue is empty and what will appear there, not just
  "No jobs"

### Requirement: The shell applies the persisted theme before first render

On startup the shell SHALL load settings and set the root `data-theme`
attribute before mounting the app, and SHALL live-update the attribute when
a settings command changes the theme.

#### Scenario: No wrong-theme frame

- **WHEN** the shell starts with a persisted `night-helm` theme
- **THEN** the first rendered frame already uses Night Helm tokens

#### Scenario: Theme command applies live

- **WHEN** an `UpdateSettings` command changes `ui.theme` while the shell
  runs
- **THEN** the `data-theme` attribute updates and the new theme renders
  without a restart
