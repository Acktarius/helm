## ADDED Requirements

### Requirement: File handoffs identify the listing session
Bounded listing windows SHALL carry an opaque `source_id` identifying their originating listing or find session. It SHALL be allocated once per session, remain stable through that session's generation changes, and differ when a replacement session is created. Exporting rendered file sources SHALL validate source identity and generation together under the same coherent source snapshot. Legacy/bare-table zero identity MUST NOT authorize exports. The additive field SHALL be reflected in shared schema snapshots and all consuming frontends without adding per-entry data or work.

#### Scenario: Returning to the same directory cannot reuse an old source
- **WHEN** a tab navigates away and back and receives a new session with the same directory and generation as an old rendered window
- **THEN** an export using the old source identity is refused and exports no files

#### Scenario: Replacement search cannot alias old hits
- **WHEN** a new find session replaces a previous session with the same numeric generation
- **THEN** old rendered source identity cannot export a hit from the replacement session
