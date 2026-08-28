## ADDED Requirements

### Requirement: Providers expose safe mutation proofs when available
A provider MAY expose an opaque serializable proof for an entry, but SHALL
claim proof support only when comparison changes for content mutation and for
the directory child-set mutation relevant to a destructive inverse. An
unsupported proof MUST make that destructive inverse unavailable; size and
second-resolution mtime alone MUST NOT be treated as sufficient proof.

#### Scenario: Same-size edit invalidates proof
- **WHEN** a provider-supported file is changed to different bytes with the same size
- **THEN** comparison with the proof recorded before that edit reports stale

#### Scenario: Unsupported proof is explicit
- **WHEN** a provider cannot supply the required proof without violating its contract
- **THEN** it reports proof unsupported rather than returning a weak token

### Requirement: Undo backups are hidden and addressed by exact tag
Providers SHALL support journal-tagged sibling backup paths needed for safe
overwrite reversal wherever they advertise overwrite undo. Normal listings
MUST hide well-formed Helm internal backup entries. Recovery and cleanup MUST
address the exact recorded tag and MUST NOT delete by prefix or wildcard.

#### Scenario: Backup does not appear in listing
- **WHEN** an overwritten destination is retained under its journal-owned backup tag
- **THEN** an ordinary listing of the parent does not expose that backup as a user entry

#### Scenario: Lookalike path is preserved
- **WHEN** a user entry resembles an undo-backup prefix but has no exact journal-owned tag
- **THEN** cleanup and recovery leave it untouched
