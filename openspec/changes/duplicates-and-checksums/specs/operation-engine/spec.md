## ADDED Requirements

### Requirement: CreateChecksum and VerifyChecksum are first-class engine requests
The operation engine SHALL execute `JobRequest::CreateChecksum` and `JobRequest::VerifyChecksum` with byte-level progress, pause/resume/cancel, and bounded report retention. `CreateChecksum` SHALL honour `ConflictPolicy` and produce undo receipts for newly created manifests; `VerifyChecksum` is read-only and SHALL NOT replace the global undo slot.

#### Scenario: Cancelled checksum creation leaves no partial manifest
- **WHEN** `CreateChecksum` is cancelled mid-hash
- **THEN** no partial `.sha256` file is observable at the destination path
