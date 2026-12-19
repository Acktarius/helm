## ADDED Requirements

### Requirement: Space usage picker on local and system disks
The desktop SHALL offer Space usage for both Local and System disks in either pane and omit it for network and archive locations.

#### Scenario: Compare a secondary drive with the system drive
- **WHEN** Space usage is active on a local disk on the left and the right pane shows a system disk
- **THEN** the right picker offers Space usage and choosing it leaves the left view active
