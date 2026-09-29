## ADDED Requirements

### Requirement: Project places are exposed through bounded typed observations
The API SHALL add a project places query addressed by pane that returns the pane's project status (disabled, not applicable, pending, none, active, invalid or unavailable), project root and file path when known, a project revision, at most 100 entries with stable identities, labels, groups, relative targets and absolute logical destinations, and at most 16 diagnostics. Folder query results SHALL carry the Project source, project provenance and the invoking pane's project status. A workspace event SHALL signal that a pane's project status or revision changed so frontends re-query instead of receiving entry payloads in the event. The API SHALL add typed errors for link-refused, stale project result, project places disabled and project places unsupported on the route; a missing target SHALL use the existing missing-folder error. These observations SHALL require a live workspace and return typed `NoWorkspace` otherwise. Public values SHALL NOT contain raw file content beyond bounded diagnostic excerpts.

#### Scenario: Invalid project is observable
- **WHEN** a pane's nearest project file is malformed
- **THEN** the project query returns status invalid with the root, file path and bounded diagnostics and zero entries

#### Scenario: Workspace is required
- **WHEN** the project places query is sent without a workspace
- **THEN** dispatch returns typed `NoWorkspace`

#### Scenario: Status change is an invalidation
- **WHEN** discovery for the left pane completes
- **THEN** a project status event names the left pane and carries no place entries

### Requirement: Project place wire additions are additive and snapshot-guarded
The new query, event, result source, provenance fields and error kinds SHALL be additive to the favorites and folder-navigation contracts of `workspace-favorites-navigation`, documented under the repository's API version narrative, and reflected together in schema snapshots, generated desktop types, CLI output and exhaustive TUI matches. Consumers that do not render project results SHALL ignore the Project source without failing.

#### Scenario: Snapshots record the addition
- **WHEN** the API schema snapshot tests run after the change
- **THEN** the snapshots include the project query, event, source value and error kinds and no existing favorite or folder shape changes
