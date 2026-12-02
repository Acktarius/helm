## ADDED Requirements

### Requirement: Unsupported inverse operations explain recovery concisely
A completed rename or trash action without safe inverse support SHALL replace Undo with an unavailable barrier and a short actionable reason. Windows trash SHALL identify the Recycle Bin as the recovery route. Provider paths and internal proof terminology SHALL NOT be needed to understand the primary reason. The original action SHALL remain successful; no weaker identity proof SHALL be substituted to arm Undo.

#### Scenario: Unsupported rename remains successful
- **WHEN** a rename completes on a provider without guarded relocation support
- **THEN** the new name exists, Undo is unavailable with a concise explanation, and no older action is offered instead
