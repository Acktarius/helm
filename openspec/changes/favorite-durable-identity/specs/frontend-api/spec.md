## ADDED Requirements

### Requirement: Favorite observations expose recorded health and identity status
Paged favorite and folder-search observations SHALL include, for each favorite result, recorded health and an identity status. Health is the last success day, the last failure day and cause, and which outcome is latest; each is absent when nothing is recorded. Identity status is one of: recorded, unsupported with a typed reason, not yet recorded, or not applicable for remote and other non-local targets. Observations SHALL NOT expose raw volume or object keys, and SHALL NOT expose candidate paths outside an activation outcome. These fields SHALL be computed from loaded state without I/O and SHALL be identical across CLI, desktop and TUI.

#### Scenario: Remote favorite reports identity not applicable
- **WHEN** a saved-connection favorite is observed
- **THEN** its identity status is not applicable and its health reflects only recorded outcomes

#### Scenario: Unsupported volume reason is observable
- **WHEN** a favorite on an exFAT volume has been opened successfully
- **THEN** its observation reports identity unsupported with the file-system reason

### Requirement: Relocation outcomes and confirmation are typed wire contracts
Activation results SHALL add typed variants for each outcome: relocation offered (favorite ID, candidate display path, opaque token, expiry), in trash, not found with a limited-coverage flag, ambiguous, volume unavailable, volume mismatch, and lookup timed out. The relocation confirm action SHALL carry the favorite ID, the token, the choice (update-and-open or open-once) and the expected favorites revision. Its results SHALL distinguish a persisted update with an Undo token, an open-once navigation, a stale offer, a revision conflict and a verification failure, and SHALL report connection and listing outcomes as 8b's activation results do. Tokens SHALL be opaque, and frontends SHALL NOT parse them. The additions SHALL be documented as additive to 8b's contract and SHALL update schema snapshots, generated desktop types, CLI output and exhaustive TUI matches together.

#### Scenario: CLI drives relocation end to end
- **WHEN** the CLI opens a renamed favorite, receives an offer and confirms Update and open with the returned token
- **THEN** a subsequent favorites query shows the new target and a listing query shows the new folder's contents

#### Scenario: Stale token is typed
- **WHEN** a confirm action carries a token from an expired offer
- **THEN** the result is the stale-offer variant and neither the store nor any pane changes
