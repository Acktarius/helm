## ADDED Requirements

### Requirement: Elevation evidence and elevated attempts are journaled through a format transition
The journal SHALL record item-failure elevation evidence, elevated-retry requests (manifest, digest, nonce, origin link) and each elevated item outcome as it arrives, using a format understood by its reader. A current reader SHALL durably record the format transition before writing these records and SHALL keep recovering valid older journals; failures read from older journals SHALL report `EvidenceUnavailable` rather than eligibility guessed from text. Readers that do not understand the format MUST refuse it. A recorded manifest SHALL be bounded to 1 MiB.

#### Scenario: Older journal failures are not eligible
- **WHEN** a journal written before this change is reopened and its access-denied failures are queried
- **THEN** each reports `Ineligible` with reason `EvidenceUnavailable` and the job otherwise recovers unchanged

#### Scenario: Older reader refuses the new format
- **WHEN** an older Helm build opens a journal containing elevated-retry records
- **THEN** it refuses the unsupported version

### Requirement: An interrupted elevated attempt is never relaunched automatically
When Helm restarts after exiting during an elevated job, recovery SHALL keep every item outcome already journaled, SHALL mark the remaining actions `Unknown`, SHALL end the job without starting the helper again, and SHALL NOT resume it through `queue recover --resume` or `ResumeRecovered`. A new elevated retry SHALL require a new explicit request with freshly taken fingerprints.

#### Scenario: Crash during an elevated job
- **WHEN** Helm is killed after the helper reported the first of three actions as `Done`
- **THEN** after restart the job reports one `Done` and two `Unknown` actions, no helper is launched, and resuming recovered work does not restart it

#### Scenario: A new request does not repeat completed work
- **WHEN** after that restart the user requests a new elevated retry including the completed action
- **THEN** the completed action is refused as `Changed` or no longer eligible, and is not performed twice
