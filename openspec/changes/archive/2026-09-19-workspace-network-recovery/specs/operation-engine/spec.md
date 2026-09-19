## ADDED Requirements

### Requirement: Provider recovery observation preserves operation safety
Operations SHALL expose bounded references to a provider-owned recovery attempt when their execution is actually waiting on it. Observations SHALL retain confirmed bytes, totals only when known, and typed current outcome; they SHALL NOT change existing journals, destination validation, cleanup, Undo or byte-exact SFTP resume guarantees. A terminated operation MUST NOT be labelled Waiting or automatically restarted because its location reconnects. Metrics SHALL use authoritative progress samples and disclose unavailable speed or estimates rather than inventing values.

#### Scenario: SFTP execution waits for retry
- **WHEN** an active copy is suspended on the provider-owned SFTP retry
- **THEN** its observation links the same attempt ID and retains confirmed progress with a waiting state; successful recovery finishes with byte-exact output

#### Scenario: Terminal job stays terminal
- **WHEN** a job has failed and its location reconnects
- **THEN** the job remains failed or needs attention until an explicit supported action, with no duplicate write

#### Scenario: Waiting does not imply progress
- **WHEN** a retry waits without confirming new bytes
- **THEN** the operation shows no advancing bytes or fabricated current throughput and follows the operations contract for elapsed time and ETA
