# vfs-write Specification (delta)

## ADDED Requirements

### Requirement: Fast copy obeys the staged write contract
A provider fast-copy operation SHALL write through the same staged-artefact
mechanism as streaming writes — including write tagging where the caller requests
it — and publish through the same atomic step, so a destination is never
observable before it is complete regardless of which path produced it. The
conformance suite SHALL exercise the fast path wherever the provider under test
advertises it, asserting staging and atomic-publish semantics identical to the
streaming path. A provider unable to honor the staged contract on some platform
SHALL not advertise fast copy there rather than bend the contract.

#### Scenario: Fast copy stages then publishes atomically
- **WHEN** a fast copy runs and the process is interrupted before publish
- **THEN** the destination path shows no partial file, and the staging artefact is discoverable by its tag exactly as a streaming write's would be

#### Scenario: Conformance covers both paths
- **WHEN** the conformance suite runs against a provider advertising fast copy
- **THEN** the staged/atomic assertions run against both the streaming and fast paths
