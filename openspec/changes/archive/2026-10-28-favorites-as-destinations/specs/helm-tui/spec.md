## ADDED Requirements

### Requirement: The terminal favorites picker offers confirmed transfers to a destination
The terminal Favorites & folders picker SHALL offer Copy selection here and Move selection here for folder results. Their hints SHALL come from the shared scoped binding metadata and SHALL be terminal-safe. The actions SHALL act on the invoking pane's chosen set, recorded through the shared capture when chosen. They SHALL open a terminal transfer confirmation that shows the operation, the source pane, the recorded item count and the destination. No job SHALL exist before the user confirms.

Enter SHALL confirm, and Escape SHALL return to the picker with its query and selection kept. Unavailable destinations and empty chosen sets SHALL show their reason instead of opening the confirmation.

Where the terminal transfer confirmation has an editable destination, plain text SHALL suggest favorites under the same rules as the desktop field:
- favorites only, with direct matches;
- no initial highlight;
- a choice fills the destination and never confirms; and
- Enter confirms the literal text.

The terminal SHALL NOT keep its own favorite store, ranking or destination resolution.

#### Scenario: Terminal copy to a favorite is confirmed
- **WHEN** the release TUI binary opens the favorites picker, highlights favorite Archive, triggers Copy selection here and confirms
- **THEN** the recorded files' bytes land in Archive's folder and exactly one job completed

#### Scenario: Escape from the confirmation creates nothing
- **WHEN** the terminal transfer confirmation opened from the picker is dismissed with Escape
- **THEN** the picker is shown again with its query and selection, and no job exists
