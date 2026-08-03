## ADDED Requirements

### Requirement: Tab history stacks are queryable

The API SHALL expose a workspace-scoped query that returns the active tab's
(or a named tab's) directory history as bounded back and forward path lists
(`VPathRepr`). The query MUST fail with a typed `NoWorkspace` error when no
workspace is open. Results MUST NOT include full directory listings — only
history stack paths.

#### Scenario: Active tab history is returned

- **WHEN** a consumer queries tab history with a live workspace after
  navigations that filled the back stack
- **THEN** the result includes those back-stack paths in order

#### Scenario: No workspace rejects history query

- **WHEN** a consumer queries tab history without a workspace
- **THEN** the API returns a typed `NoWorkspace` error
