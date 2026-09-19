## ADDED Requirements

### Requirement: Native desktop proves remote recovery and complete networking flow
The existing native desktop harness SHALL exercise N13–N14 plus startup summary, deliberate disconnect, failed restore, folder denied/missing and operation-state variants using real bridge/core commands and controlled fixtures. Final acceptance SHALL walk N01–N22 across the three networking changes, check keyboard/focus, resize, themes and operation links, and record native evidence separately from static mockups. Unavailable OS runtime coverage SHALL be reported explicitly rather than counted as passed.

#### Scenario: Recover the right pane
- **WHEN** a real SFTP fixture interrupts a tab while the sibling pane remains local
- **THEN** the native app presents N13 then the actual terminal or restored state, keeps the sibling usable and preserves the remote breadcrumb without late navigation theft

#### Scenario: Startup avoids a modal storm
- **WHEN** several saved locations require user action at launch
- **THEN** local panes become usable, no credential modal opens automatically, and one dismissible summary opens the per-record reasons

#### Scenario: Final network walkthrough
- **WHEN** all three networking changes are implemented
- **THEN** the evidence maps N01–N22 to command-backed screens and checks narrow windows, keyboard access and truthful queue outcomes
