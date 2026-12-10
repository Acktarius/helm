## ADDED Requirements

### Requirement: Local working-copy badges in ordinary panes

With SVN enabled, local listings SHALL discover working copies asynchronously and expose row-aligned SVN content, properties, tree conflicts and folder rollups. Panes SHALL use the Git status palette for equivalent states, show N for unversioned entries and prefer direct folder status over a rollup.

#### Scenario: Mixed listing

- **WHEN** A user browses a working copy with an unversioned folder and a property-only modification
- **THEN** the folder shows N and the modified property appears in the status description after the local scan completes
