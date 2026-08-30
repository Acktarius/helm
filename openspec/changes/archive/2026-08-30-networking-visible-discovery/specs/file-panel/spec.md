## ADDED Requirements

### Requirement: Remote provider identity is unmistakable in pane chrome
Core SHALL label an SFTP pane with the longest matching mounted remote Location label.
A saved connection mount SHALL use its nickname; a direct SFTP mount SHALL use a
core-owned `user@host` identity with a non-default port when needed. The desktop SHALL
accent the provider chip for Network and Sftp kinds using existing theme tokens while
retaining current muted treatment for local/system providers. The frontend MUST NOT
compose or parse server identity.

#### Scenario: Saved SFTP pane names connection
- **WHEN** a pane browses beneath an SFTP mount created from saved connection `work-box`
- **THEN** its provider kind is Sftp and its visible provider label is `work-box`

#### Scenario: Direct SFTP pane names server
- **WHEN** a pane browses beneath a direct SFTP mount for `alice@nas.local` on the default port
- **THEN** its provider label is `alice@nas.local` rather than the constant `SFTP`

#### Scenario: Remote families are accented
- **WHEN** pane chrome reports Network or Sftp provider kind
- **THEN** its labelled provider chip uses a remote-family accent that remains readable in shipped light and dark themes

#### Scenario: Local chip stays quiet
- **WHEN** pane chrome reports System or Local provider kind
- **THEN** its provider chip retains the existing muted hierarchy
