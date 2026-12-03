## ADDED Requirements

### Requirement: FakeVfs supports staged read-back with corruption faults
FakeVfs SHALL implement staged read-back for its in-memory writes, advertised by default and switchable off per instance. It SHALL count staged read-back bytes separately from source reads. The fault-injection hook SHALL be able to corrupt a chosen byte of a staged artefact before read-back, and to fail read-back with a chosen error, so verification failures are reproducible without real storage.

#### Scenario: Corruption fault produces a mismatch
- **WHEN** a fault schedule corrupts byte 0 of the staged artefact for `/dst/a.bin` and a verified copy writes it
- **THEN** the check observes the corrupted byte and the destination is never published

#### Scenario: Read-back can be turned off
- **WHEN** a FakeVfs instance is built with staged read-back disabled
- **THEN** it does not advertise the capability, and a verified copy into it is refused before a job exists
