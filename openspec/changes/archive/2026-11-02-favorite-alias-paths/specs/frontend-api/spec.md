## ADDED Requirements

### Requirement: Alias path outcomes are typed observations
The API SHALL expose alias-path classification and resolution inside 8b's folder query and pick-only results. A result SHALL carry the stored alias spelling, the favorite ID, the display form of the rest, the typed destination, the display form of the destination, directory intent and the store revision. The API SHALL expose bounded alias completion windows with a more flag, and these typed errors: unknown alias (entered name, at most 5 suggestions with IDs, literal-name hint); alias unavailable (cause); invalid alias path (reason: empty, too long, forbidden character, escapes target, or unsupported separator); target needs repair (favorite ID and cause); not a folder destination (favorite ID); stale resolution (expected and current revision). Frontends SHALL submit entry text and render core's classification. They SHALL NOT decide for themselves whether text is an alias path. Public values SHALL contain no credentials. These observations SHALL require a live workspace, except the read-only resolution used by `helm-cli` one-shot commands. Without a workspace they SHALL return typed `NoWorkspace`.

#### Scenario: Frontends agree because core classifies
- **WHEN** the desktop and the TUI submit the same entry text `@proj/src` against the same store revision
- **THEN** both receive an identical typed classification, destination and display form from core

#### Scenario: Unknown alias carries actionable data
- **WHEN** `@lo` is resolved and aliases `logs` and `local` exist
- **THEN** the typed error names `lo`, lists both favorites with IDs and includes the `./@lo` literal hint

`ResolvedAliasPath.existing_tabs` SHALL carry cached typed `FolderExistingTab` matches bounded by workspace tab count. Matching SHALL use the same typed folder identity and route eligibility as ordinary folder search, without provider I/O, search candidate construction or alias index rebuilds. Pure workspace-free alias resolution SHALL leave it empty. Native child completion results and stale current resolutions SHALL carry matches for their own exact typed target, never inherited parent or previously displayed target matches. Missing fields SHALL decode as empty; empty fields SHALL be omitted on serialization under the existing API v2 compatibility policy.

#### Scenario: Alias tab observations survive the wire without changing legacy omission
- **WHEN** a resolved alias carries matching pane, tab ID and route generation, or a legacy result omits the field
- **THEN** the typed observations roundtrip exactly, and the omitted field decodes empty and stays omitted on serialization

### Requirement: Alias wire changes update every consumer deliberately
The alias additions to 8b's folder query, pick-only, completion and error shapes SHALL be introduced with a compatibility and version narrative in the repository's API versioning mechanism. The same change SHALL update the committed schema snapshot, generated desktop types, CLI output and exhaustive TUI matches. Existing 8b result and error variants SHALL keep their meaning. A consumer that predates alias results SHALL NOT be sent `@alias` text in place of a typed destination.

`Query::ValidateTransfer` SHALL accept an optional alias expectation carrying a selected picker's displayed exact typed identity, including native completion names. Core SHALL validate that expectation against retained completion provenance and the current alias snapshot; it SHALL NOT select a native path by matching raw display text to a cache entry. Omitting this field SHALL preserve the existing request wire and ordinary validation behavior.

#### Scenario: Snapshot changes only deliberately
- **WHEN** the alias result, completion and error shapes are added
- **THEN** the schema snapshot test fails until the snapshot is updated in the same change, and the generated TypeScript matches it
