## ADDED Requirements

### Requirement: Dynamic targets are stored as validated template variants
The favorites store SHALL add two target variants: a local template, and a remote template holding a saved-connection ID plus a provider-relative template. Both SHALL store only the canonical template text defined by `dynamic-folder-targets`. Loading and every mutation SHALL validate the grammar, token placement, local-only token rules and bounds: at most 4,096 UTF-8 bytes and 32 tokens per template, 128 bytes per environment name, and 255 bytes per newest-child pattern, all within the store's existing 64 KiB per-target bound. An invalid dynamic target in a loaded document SHALL fail the load with a typed error naming the record ID and byte offset, and SHALL NOT fall back to an empty or partial collection. A rejected mutation SHALL leave the durable and live collections unchanged. A dynamic target's identity SHALL be its variant, connection reference and canonical template, so it never matches a literal folder target when an already-saved target is detected. The store SHALL never persist resolved paths, preview results or environment values.

#### Scenario: Dynamic record round trips exactly
- **WHEN** a local template `{documents}/Reports/{yyyy}` and a remote template `/var/log/{yyyy-mm-dd}` are saved and loaded through a fresh store handle
- **THEN** both records keep their IDs, labels, variants, connection reference and canonical template text byte for byte

#### Scenario: Hand-edited invalid token fails loudly
- **WHEN** a store file is edited to contain a template with `{month}`
- **THEN** loading returns a typed invalid-template error naming that record and offset, prior live favorites are preserved, and mutation stays unavailable until the file is repaired

#### Scenario: Resolved values are never written
- **WHEN** a dynamic favorite is resolved, previewed and opened several times
- **THEN** the store file and its revision are unchanged

#### Scenario: Current folder saved while a template resolves there
- **WHEN** Add current saves `/home/me/Documents/Reports/2026` while a template favorite currently resolves to the same folder
- **THEN** a new literal favorite is created and the template favorite is unchanged

### Requirement: Dynamic targets use a gated schema version
Documents containing at least one dynamic target SHALL declare the dynamic-target schema version. This is the next schema version after the one in effect when this change lands, and it includes every earlier version's content. A transaction SHALL publish the dynamic-target version only while the collection contains a dynamic target. Removing the last dynamic target SHALL publish the lowest version the remaining content needs. The first publish that raises the version for a dynamic target SHALL first create a recoverable exclusive backup of the prior document. A backup failure SHALL abort the publish and leave the prior document intact. Builds that do not support the dynamic-target version SHALL report a typed unsupported-version error naming the found and supported versions. A document that declares an earlier version but contains a dynamic target variant SHALL fail with a typed error.

#### Scenario: Store without dynamic targets keeps its version
- **WHEN** a collection with only literal and remote-folder favorites is saved
- **THEN** the document keeps the version it needed before this change

#### Scenario: First dynamic save keeps a backup
- **WHEN** the first dynamic favorite is saved into an existing store
- **THEN** the prior document is preserved as a recoverable backup before the file declares the dynamic-target version

#### Scenario: Older build rejects clearly
- **WHEN** a build without dynamic-target support opens a document that declares the dynamic-target version
- **THEN** it reports the unsupported version by number, does not substitute an empty collection, and does not rewrite the file

#### Scenario: Removing the last dynamic favorite lowers the version
- **WHEN** the only dynamic favorite is removed
- **THEN** the next published document declares the lowest version its remaining content needs

### Requirement: The store example documents dynamic targets
The checked store example SHALL include local date, known-folder, environment, newest-child and repository-root templates plus a remote date template. It SHALL document the token table, the escape rules, native-form conversion, the bounds and the version rule, and it SHALL load through the production parser.

#### Scenario: Dynamic example parses
- **WHEN** the checked example is loaded by the production parser
- **THEN** it succeeds and yields each documented dynamic record with its canonical template
