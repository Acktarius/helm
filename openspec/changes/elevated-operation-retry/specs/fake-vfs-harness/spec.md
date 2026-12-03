## ADDED Requirements

### Requirement: A scripted fake elevation port
`helm-testkit` SHALL provide a `FakeElevationPort` implementing the `helm-platform` elevation port. Tests SHALL be able to script its availability (available or any typed unavailable reason) and, per request, its consent outcome (approve, decline, consent unavailable, launch failure, helper refusal) and per-action behavior (perform, report a typed refusal, stop after N actions to simulate a crash). An approved request SHALL perform its actions on a privileged view of `FakeVfs` that ignores scripted access-denied faults but still enforces existence, fingerprints, links and no-replace rules, and SHALL record every manifest it received with its digest so tests can assert exactly what was requested. Consent latency and launch deadlines SHALL follow the stepped test clock.

#### Scenario: Approved fake retry bypasses only the access fault
- **WHEN** `FakeVfs` scripts access denied for writes into `/protected`, a copy into it fails, and the fake port approves the elevated retry
- **THEN** the file is published in `/protected` through the privileged view and the port records exactly one manifest with one `CopyFile` action

#### Scenario: Fingerprint checks still apply in the fake
- **WHEN** a test changes the source in `FakeVfs` after the manifest is built and the fake port approves
- **THEN** the action reports `Changed` and the destination is not created

#### Scenario: Expiry follows the test clock
- **WHEN** the fake port is scripted to answer consent after the launch deadline on the stepped clock
- **THEN** the request ends with `HelperRefused` naming expiry
