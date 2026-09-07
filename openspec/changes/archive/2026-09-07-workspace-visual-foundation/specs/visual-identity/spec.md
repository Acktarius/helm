## ADDED Requirements

### Requirement: Approved workspace refresh governs the next implementation
The desktop workspace redesign SHALL treat design/workspace-refresh/PLAN.md, VISUAL-CONTRACT.md and the three approved image hashes as its implementation input. Historical V2-d exploration requirements and artifacts SHALL remain historical records; the refresh MUST NOT restart a candidate contest or replace the approved images. The implementation decision SHALL amend ADR-0072's palette and icon rules while applying the explicitly approved 27/33/39px density correction and retaining motion and semantic-token constraints.

#### Scenario: Approved direction is preserved
- **WHEN** one of the four workspace redesign changes is implemented
- **THEN** its visual decisions and evidence trace to the approved workspace images rather than an unapproved alternate.

#### Scenario: Identity amendment is recorded
- **WHEN** the foundation is finalized
- **THEN** the new decision identifies the superseded palette/icon clauses and retained constraints, with links from the completed change.
