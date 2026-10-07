## ADDED Requirements

### Requirement: Favorites and folder navigation expose bounded typed observations
The API SHALL expose paged ordered favorites, combined folder search and asynchronous local completion observations through core dispatch. Results SHALL include opaque record/result/tab identities as applicable, typed targets, source and display metadata, store revision/query generation, total/more or incomplete coverage, and no more than the allowed requested window. Favorite management results SHALL distinguish persisted success, existing-target no-op, revision conflict, invalid identity/alias/slot, limit, load/save failure and unresolved connection. All these observations SHALL require a live workspace and return typed `NoWorkspace` otherwise.

#### Scenario: Frontends cannot accidentally search only one page
- **WHEN** a folder query matches entries beyond the first stored-favorite window
- **THEN** its result reflects matches from the complete core collection and remains within the requested page size

#### Scenario: Stale page belongs to an explicit revision
- **WHEN** favorites change between page requests or a completion query is replaced
- **THEN** the response identifies the applicable revision/generation or rejects the stale cursor rather than merging unrelated result sets

#### Scenario: Workspace is required
- **WHEN** favorite search, management observation or completion is queried without a workspace
- **THEN** dispatch returns typed `NoWorkspace`

### Requirement: Activation and mutation arguments carry identity and captured intent
Favorite and folder actions SHALL carry stable IDs or validated explicit paths, destination mode, captured pane/tab IDs and relevant route generations. Editor mutations SHALL include expected store revision. Favorite IDs SHALL take the place of names as mutation identity; legacy name-only navigation SHALL succeed only for an unambiguous label, and conflicting ID/name arguments SHALL fail. Results SHALL distinguish connection acceptance, listing completion, persistence outcome, cancellation and stale target instead of returning a single misleading success bit. Public values SHALL contain no secret credentials.

#### Scenario: Ambiguous legacy input is actionable
- **WHEN** a name-only command matches multiple favorites
- **THEN** the API reports ambiguity with stable identities for disambiguation and no navigation occurs

#### Scenario: Late connection is not a successful listing
- **WHEN** a connection is accepted but its target folder later fails to list
- **THEN** observations expose the loading/failure transition and cause without asserting that the destination was successfully listed

### Requirement: Favorite wire changes update every consumer deliberately
The v2 paged `Query::Hotlist` shape and stable-ID command schema SHALL be introduced with an explicit compatibility/version narrative and updated schema snapshots, generated desktop types, CLI grammar/output and exhaustive TUI consumers. Consumers SHALL not fabricate legacy mount paths for durable remote targets. Existing CLI name navigation SHALL retain unambiguous behavior and report new ambiguity/repair errors explicitly. The new desktop SHALL use bounded observations, not a hidden complete-list compatibility endpoint.

#### Scenario: Restarted CLI and desktop share migrated records
- **WHEN** CLI creates or edits a v2 favorite and a fresh desktop reads the store
- **THEN** both observe the same identity/target/order through their updated wire contracts

#### Scenario: TUI consumes an unresolved remote record
- **WHEN** the updated TUI reads a migrated favorite needing repair
- **THEN** its API/store consumer preserves the record and typed reason without panicking or inventing a navigable path
