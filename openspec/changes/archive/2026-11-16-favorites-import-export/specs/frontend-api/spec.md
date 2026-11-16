## ADDED Requirements

### Requirement: Favorites import and export use typed, bounded API contracts
The API SHALL accept an import preview request with a source kind (Total Commander, Double Commander, Explorer Quick Access, GTK bookmarks or Helm favorites file), a file path where the source needs one, an encoding choice and at most 32 variable overrides. The request SHALL be accepted without blocking the workspace. It SHALL return a preview identity that reads as pending, ready or failed. Preview observations SHALL be paged windows of candidates, 50 by default and 200 at most, with an optional status filter. Each observation SHALL report counts by status, the source digest, the store revision, the options used and whether the store limits are exceeded. A workspace SHALL hold at most one pending import preview. Starting a new preview or cancelling SHALL discard the previous one, and a discarded identity SHALL return a typed stale-preview error. Apply SHALL name the preview identity and expected store revision, plus explicit candidate selections or exclusions. It SHALL return the created favorite and group IDs, the new revision and Undo availability. Otherwise it SHALL return a distinct typed error for stale preview, revision conflict, limit exceeded, nothing selected, no store or store load failure. Export SHALL accept a format (Helm favorites file or GTK bookmarks), a destination path and an overwrite confirmation. It SHALL return counts written and dropped, or a typed destination-exists, forbidden-destination or I/O error. No import or export value SHALL contain credentials. All of these calls SHALL require a live workspace and SHALL otherwise return typed `NoWorkspace`. Wire changes SHALL update the schema snapshots, generated desktop types, CLI output and exhaustive TUI consumers together.

Ambiguous candidates SHALL expose their matching-connection count in candidate observations. The complete matching connection IDs SHALL be available through a separate preview-bound `FavoritesImportConnectionMatches` query, paged 50 by default and 200 at most. Candidate pages SHALL NOT duplicate complete ambiguity ID sets into every row. The matching query SHALL read only the cached ready preview, preserve deterministic ID order, reject discarded identities with the typed stale-preview result, and use the same live-workspace and invalid-limit rules. Source-wide reports SHALL contain at most 10,000 items; repeated numeric removal observations SHALL be aggregated while preserving their full totals in `note_counts`. If other source reports still exceed the response bound, preview SHALL fail with a typed limit error and no partial ready observation.

#### Scenario: Dense ambiguity details remain paged
- **WHEN** many source candidates match the same large saved-connection set
- **THEN** ordinary candidate pages carry counts, and paging the matching-ID query retrieves every ID without repeating the complete set in each candidate row

#### Scenario: Large preview is paged
- **WHEN** a preview has 2,000 candidates and a frontend requests offset 1,900 with length 200
- **THEN** it receives the last 100 candidates together with total counts, and requesting length 500 returns a typed invalid-limit error

#### Scenario: Replaced preview cannot be applied
- **WHEN** a second preview starts before the first is applied and apply names the first preview
- **THEN** apply returns a typed stale-preview error and the store is unchanged

#### Scenario: Explorer preview reports pending, then ready
- **WHEN** an Explorer Quick Access preview is requested on Windows
- **THEN** the request returns immediately with a pending preview identity, and a later observation reports ready candidates or a typed failure
