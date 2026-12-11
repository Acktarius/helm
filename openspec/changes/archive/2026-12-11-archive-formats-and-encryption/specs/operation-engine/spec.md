## ADDED Requirements

### Requirement: Jobs park on archive password questions without journaling secrets
The operation engine SHALL support a parked `ArchivePassword` question (archive path, encryption method, attempt number, purpose `Read` or `Create`) for any job item whose archive provider returns `ArchivePasswordRequired` or `ArchivePasswordRejected`. The question SHALL follow the existing parked-question contract: it is resolved by a command, survives the frontend that parked it, and is visible in queue inspection. Its answers SHALL be `Retry`, `SkipEncrypted` (read purpose only), and `Cancel`. A job that holds a password for its lifetime SHALL keep that password from being evicted by the session store's unmount rule until the job ends. A pending encrypted Pack job resumed after restart SHALL park with purpose `Create` instead of packing without encryption. Journal records for these questions and answers MUST NOT contain password material.

#### Scenario: Parked password question survives the frontend
- **WHEN** the frontend that submitted an Unpack job of an encrypted archive exits while the job is parked on `ArchivePassword`, and a new frontend starts against the same queue
- **THEN** the job is still parked and resolvable with `archive.unlock` followed by `Retry`

#### Scenario: Resumed encrypted pack never packs in clear
- **WHEN** a process exits with an encrypted Pack job pending and a new process resumes the queue
- **THEN** the job parks with purpose `Create` and no destination archive is published until a password is supplied

#### Scenario: Wrong password re-parks with a higher attempt
- **WHEN** a parked job is answered `Retry` after `archive.unlock` stored a ZipCrypto password that later fails the CRC check
- **THEN** the job parks again with the attempt number increased and no item destination for that member is published
