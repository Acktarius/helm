## ADDED Requirements

### Requirement: Runtime arrival evidence is independent of undo
An explicit rename SHALL retain its pre-mutation object identity and a successful explicit mkdir SHALL retain its observed result identity, when available. Each job SHALL retain at most 16 runtime arrival observations. These observations SHALL NOT become undo effects, mutation authority, durable receipts or journal records. Ordinary copy and bulk move SHALL NOT add identity probes per item.

#### Scenario: A renamed destination is replaced
- **WHEN** a different object replaces a completed rename destination
- **THEN** the original runtime identity cannot be replaced by the new object's identity to justify a cursor landing
