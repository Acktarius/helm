## ADDED Requirements

### Requirement: SFTP provider participates in write conformance
When `SftpProvider` advertises write-side capabilities, it SHALL be registered
in the shared `vfs-write` conformance suite (or an equivalent fixture-backed
integration harness that runs the same semantic cases) for the capabilities it
claims. Cases that require watch MUST remain skipped. Atomic-publish cases MUST
run when `atomic_publish` is true and MUST be skipped (not failed) when false.

#### Scenario: Conformance covers advertised write caps
- **WHEN** the SFTP conformance registration runs against a fixture server
- **THEN** mkdir / write-read roundtrip / delete / rename cases that match
  advertised capabilities pass, and watch-dependent cases are skipped
