## ADDED Requirements

### Requirement: Listing metadata can carry verified object identity

Provider metadata MAY include bounded opaque object identity evidence. When supplied, the evidence SHALL survive an in-place rename and distinguish a replacement object from the original. Providers unable to establish this continuity SHALL supply no evidence. Listing workers SHALL carry the evidence into core's internal listing state without adding synchronous provider reads to pane commands or exposing object identity in frontend row payloads. Rename cursor reconciliation SHALL require matching source and destination evidence; absent or mismatched evidence SHALL NOT be treated as a verified rename destination.

#### Scenario: Rename preserves identity
- **WHEN** a provider with identity support renames a file within its directory
- **THEN** the destination metadata carries the same identity as the captured source and the confirmed rename can retain its cursor

#### Scenario: Replacement is a different object
- **WHEN** another object replaces the rename destination before reconciliation observes its metadata
- **THEN** its identity differs and reconciliation does not follow it as the renamed source

#### Scenario: Unsupported identity stays explicit
- **WHEN** a provider or filesystem cannot supply usable identity evidence
- **THEN** metadata carries no evidence and reconciliation declines to claim verified rename continuity
