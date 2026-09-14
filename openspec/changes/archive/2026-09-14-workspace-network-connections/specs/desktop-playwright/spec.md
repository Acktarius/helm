## ADDED Requirements

### Requirement: Native desktop proves unified connection setup and management
The existing native harness SHALL exercise N06–N12, N15–N16, N18, N20–N21 and N19 integration through real core commands and fake/local network fixtures. It SHALL verify field validation, protocol draft retention, optional secret storage, first/changed key steps, OS wait abandonment, dirty editing, rename/forget and connected-but-unsaved outcomes. Visual evidence SHALL use the common modal/form composition, reviewed image corrections, both supported desktop test sizes and semantic themes; OS differences SHALL be recorded honestly.

#### Scenario: Successful explicit connection
- **WHEN** the user completes setup for a fixture endpoint
- **THEN** the intended pane contains the endpoint's marker and saved state matches explicit choices

#### Scenario: Denied trust
- **WHEN** a changed host key is reported
- **THEN** the real modal has no accept override and no connection is registered

#### Scenario: Connection then save error
- **WHEN** record storage is denied after fixture connection succeeds
- **THEN** Retry save leaves the same mount usable and does not invoke another authentication
