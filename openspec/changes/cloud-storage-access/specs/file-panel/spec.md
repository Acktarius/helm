## MODIFIED Requirements

### Requirement: Remote provider identity is unmistakable in pane chrome
Core SHALL label an SFTP or cloud pane with the longest matching mounted remote Location label.
A saved connection mount SHALL use its nickname; a direct SFTP mount SHALL use a
core-owned `user@host` identity with a non-default port when needed; a direct cloud mount
SHALL use a core-owned `<remote>:` identity with its root when one is set. The desktop SHALL
show that identity on the first breadcrumb (provider glyph plus nickname) for Network,
Sftp and Cloud kinds using existing theme tokens, with no standalone provider chip beside
the path, while retaining quiet treatment for local/system locations. The frontend
MUST NOT compose or parse server or remote identity.

#### Scenario: Saved SFTP pane names connection
- **WHEN** a pane browses beneath an SFTP mount created from saved connection `work-box`
- **THEN** its provider kind is Sftp and its visible provider label is `work-box`

#### Scenario: Direct SFTP pane names server
- **WHEN** a pane browses beneath a direct SFTP mount for `alice@nas.local` on the default port
- **THEN** its provider label is `alice@nas.local` rather than the constant `SFTP`

#### Scenario: Direct cloud pane names remote
- **WHEN** a pane browses beneath a direct cloud mount of remote `media` with root `/Photos`
- **THEN** its provider kind is Cloud and its provider label is `media:/Photos`

#### Scenario: Remote families are accented
- **WHEN** pane chrome reports Network, Sftp or Cloud provider kind
- **THEN** its first breadcrumb uses a remote-family accent that remains readable in shipped light and dark themes

#### Scenario: Local first crumb stays quiet
- **WHEN** pane chrome reports System or Local provider kind
- **THEN** its first breadcrumb retains the existing muted hierarchy

## ADDED Requirements

### Requirement: Rows show online-only and always-kept availability
The desktop and TUI panels SHALL render a quiet availability marker from the row's core-provided availability. Online-only and always-kept entries each get a distinct marker, and ordinary entries get none. Each marker SHALL have an accessible name ("Online-only", "Always kept on this device") and a text equivalent in the TUI. The marker SHALL NOT trigger any request or change row height. Both markers SHALL meet the existing contrast gate in shipped light and dark themes.

#### Scenario: Online-only row is marked
- **WHEN** a listing window contains an online-only file
- **THEN** its row shows the online-only marker with accessible name "Online-only", and an ordinary neighbour shows no marker

#### Scenario: Marker adds no requests
- **WHEN** a window of rows with mixed availability is rendered
- **THEN** no additional core query or provider call is made beyond the window query
