## ADDED Requirements

### Requirement: Live-chrome acceptance observes domain effects
Shell acceptance SHALL prove sort order from fixture rows, typed breadcrumb navigation, committed filter, exact displayed `WindowResult` count/rows, clear state, WebKit focus return, and local Location navigation. It SHALL assert the specified real-WebKit accessible structure. Placeholder rows, direct bridge/core inspection, a pane-chrome total, or presentation-only arrows/badges MUST NOT satisfy the gate.

#### Scenario: Chrome acceptance fails on a stub
- **WHEN** shell returns placeholders or controls do not mutate core-owned state
- **THEN** dedicated acceptance fails because expected fixture rows, ordering, paths, window counts, accessibility attributes, focus, or navigation effects are absent
