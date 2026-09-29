## ADDED Requirements

### Requirement: Favorites can store fixed left and right pairs
The store SHALL support a pair record kind alongside the single-folder favorite. A pair SHALL hold exactly one left target and exactly one right target. Each target SHALL use a target form a single-folder favorite accepts. A pair SHALL follow the same rules as other records for stable ID, label, optional group, alias, quick-key slot and saved order. Pairs SHALL count toward the 10,000-record limit, and each side SHALL be subject to the 64 KiB encoded-target limit. Both sides SHALL be validated before a mutation is published. An invalid side SHALL reject the whole mutation with a typed error that names the side. The same target MAY appear on both sides. Adding a pair whose left and right targets both equal those of an existing pair SHALL return the first such pair in saved order without changing it. A pair and a single-folder favorite that share a target SHALL remain independent records. A new pair SHALL NOT contain an unresolved legacy target.

#### Scenario: Pair round trips through a fresh store
- **WHEN** a pair with a local left target and a saved-connection right target is added, and the store is reloaded through a fresh handle
- **THEN** its ID, label, group, alias, quick key, order and both typed targets are preserved exactly, each on its own side

#### Scenario: Adding the same pair reveals the existing record
- **WHEN** a pair is added whose left and right targets both equal those of an existing pair
- **THEN** the existing pair is returned, and no record, label or order changes

#### Scenario: An invalid side rejects the whole pair
- **WHEN** a pair mutation has a valid left target and a right target that exceeds the target limit or names no valid form
- **THEN** a typed error names the right side, and the durable and live collections stay unchanged

### Requirement: Targets can carry an optional arrival view preset
A single-folder target and each side of a pair SHALL be able to carry an optional view preset. Each preset field SHALL be optional:
- sort key (`name`, `ext`, `size` or `mtime`) together with a direction (`asc` or `desc`)
- a name-filter pattern of 1 to 256 UTF-8 bytes with no control characters, using the listing quick-filter matching rules
- hidden-entry visibility, `show` or `hide`
- a cursor landing of `newest-file`

An absent field SHALL mean the preset leaves that view aspect unchanged. A preset with no fields SHALL be stored as no preset. A preset SHALL NOT contain commands, scripts or any path other than its target. An invalid value, or a sort key without a direction, SHALL fail with a typed field error and leave the collection unchanged.

#### Scenario: Partial preset round trips
- **WHEN** a favorite is saved with only a sort of `mtime` `desc` and a `newest-file` landing, and is then reloaded
- **THEN** exactly those two preset fields are present, and the filter and hidden-entry fields remain absent

#### Scenario: Invalid preset filter is refused
- **WHEN** an edit sets a preset filter longer than 256 UTF-8 bytes or containing a newline
- **THEN** the edit fails with a typed field error, and the favorite and store revision are unchanged

### Requirement: The store writes the lowest schema version its contents need
The store SHALL read v1 (through the existing legacy migration), v2 and v3 documents. It SHALL publish v2 while no record is a pair and no target carries a preset. It SHALL publish v3 when at least one such record exists.

The first v3 publish over a v2 document SHALL create an exclusive, recoverable backup of the v2 document, and it SHALL do so before publishing. An existing backup SHALL NOT be overwritten.

A transaction that removes the last pair and the last preset SHALL publish v2. A v3 document SHALL declare `version = 3`, so builds that support only v2 report an unsupported version instead of misreading fields.

Unknown fields, versions above 3, and pair or preset fields inside a document that declares v2 SHALL fail with typed errors, never an empty replacement collection. Backup failure SHALL prevent the v3 publish and leave the v2 document intact.

#### Scenario: Collections without places stay v2
- **WHEN** a v2 store is edited by adding, reordering and grouping single-folder favorites without presets
- **THEN** the published document still declares v2, and no backup is created

#### Scenario: First pair upgrades with a backup
- **WHEN** the first pair is added to a v2 store
- **THEN** a recoverable copy of the prior v2 document exists before the v3 document is published, and a fresh load returns every earlier record unchanged plus the pair

#### Scenario: Removing the last place feature returns to v2
- **WHEN** the only pair is removed and the only preset is cleared in later transactions
- **THEN** the next published document declares v2 and can be loaded by v2 rules

#### Scenario: Backup failure blocks the upgrade
- **WHEN** the v2 backup cannot be created while adding the first preset
- **THEN** the mutation fails with an actionable typed error, the v2 document is unchanged, and no v3 success is reported

### Requirement: The checked example documents places and downgrade
The checked `hotlist.toml.example` SHALL include a valid v2 example and a valid v3 example. The v3 example SHALL contain a pair with a preset on each side and a single-folder favorite with a partial preset. Both examples SHALL load through the store's own validation. The accompanying documentation SHALL describe the field bounds, the rule that a file is written as v3 only when needed, the v2 backup, and how to downgrade. To downgrade, the user either removes pairs and presets so the next write is v2, or explicitly restores the backup and loses later edits.

#### Scenario: Example documents load
- **WHEN** the checked v2 and v3 examples are loaded by the store's tests
- **THEN** both load successfully with the documented records, targets and presets
