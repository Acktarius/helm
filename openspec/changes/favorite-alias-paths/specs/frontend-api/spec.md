## ADDED Requirements

### Requirement: Alias path outcomes are typed observations
The API SHALL expose alias-path classification and resolution inside 8b's folder query and pick-only results. A result SHALL carry the stored alias spelling, the favorite ID, the display form of the rest, the typed destination, the display form of the destination, directory intent and the store revision. The API SHALL expose bounded alias completion windows with a more flag, and these typed errors: unknown alias (entered name, at most 5 suggestions with IDs, literal-name hint); alias unavailable (cause); invalid alias path (reason: empty, too long, forbidden character, escapes target, or unsupported separator); target needs repair (favorite ID and cause); not a folder destination (favorite ID); stale resolution (expected and current revision). Frontends SHALL submit entry text and render core's classification. They SHALL NOT decide for themselves whether text is an alias path. Public values SHALL contain no credentials. These observations SHALL require a live workspace, except the read-only resolution used by `helm-cli` one-shot commands. Without a workspace they SHALL return typed `NoWorkspace`.

#### Scenario: Frontends agree because core classifies
- **WHEN** the desktop and the TUI submit the same entry text `@proj/src` against the same store revision
- **THEN** both receive an identical typed classification, destination and display form from core

#### Scenario: Unknown alias carries actionable data
- **WHEN** `@lo` is resolved and aliases `logs` and `local` exist
- **THEN** the typed error names `lo`, lists both favorites with IDs and includes the `./@lo` literal hint

### Requirement: Alias wire changes update every consumer deliberately
The alias additions to 8b's folder query, pick-only, completion and error shapes SHALL be introduced with a compatibility and version narrative in the repository's API versioning mechanism. The same change SHALL update the committed schema snapshot, generated desktop types, CLI output and exhaustive TUI matches. Existing 8b result and error variants SHALL keep their meaning. A consumer that predates alias results SHALL NOT be sent `@alias` text in place of a typed destination.

#### Scenario: Snapshot changes only deliberately
- **WHEN** the alias result, completion and error shapes are added
- **THEN** the schema snapshot test fails until the snapshot is updated in the same change, and the generated TypeScript matches it
