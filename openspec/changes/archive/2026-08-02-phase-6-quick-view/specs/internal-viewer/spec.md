## ADDED Requirements

### Requirement: Workspace may hold a quick-view ViewerSession beside F3
The workspace SHALL allow an optional quick-view `ViewerSession` in addition
to the F3 internal viewer session. The quick-view session MUST use the same
streaming / bounded-buffer contract as the F3 viewer. The F3 session
lifecycle (`view.open` replaces prior F3 session; `view.close` clears F3)
MUST NOT clear the quick-view session, and vice versa.

#### Scenario: Two sessions coexist
- **WHEN** an F3 viewer session is open and quick view is enabled with a
  previewable cursor file
- **THEN** both sessions are independently queryable

#### Scenario: Closing F3 leaves quick view
- **WHEN** `view.close` runs while quick view is enabled
- **THEN** the quick-view session remains available for query
