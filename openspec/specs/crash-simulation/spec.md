# crash-simulation Specification

## Purpose
TBD - created by archiving change phase-3a-i-write-path-harness. Update Purpose after archive.
## Requirements
### Requirement: An in-flight write can be abandoned at a chosen instant
The harness SHALL let a test abandon a write handle at a chosen point — after a given number of bytes or a given number of calls — simulating a process that died mid-operation, and then **inspect the resulting state of the medium**.

This is what makes a data-safety claim testable rather than asserted. "A cancelled operation leaves no orphaned partial state" (`ARCHITECTURE.md` §8.5) is only meaningful if a test can produce the abandonment and then look at what survived.

#### Scenario: Abandoning mid-write leaves nothing at the final name
- **WHEN** a write is abandoned after some bytes have been accepted
- **THEN** inspecting the medium shows no entry at the destination path

#### Scenario: Abandoning does not corrupt an existing file
- **WHEN** a write targeting an existing path is abandoned partway
- **THEN** the original content is still readable in full

#### Scenario: The medium can be inspected for leftovers
- **WHEN** a test abandons a write and then enumerates the destination's directory
- **THEN** it can assert exactly what remains, including whether any temporary artefact was left behind

### Requirement: Abandonment is available for both in-memory and real providers
The mechanism SHALL work against the in-memory provider — where it is exact and deterministic — and against a real filesystem provider, where a test inspects a temporary directory after abandoning a handle. Otherwise the guarantee would be proven only where it is easy and left unverified where it matters.

#### Scenario: The same abandonment assertion holds on a real filesystem
- **WHEN** the abandonment scenarios run against the real-filesystem provider in a temporary directory
- **THEN** they hold identically to the in-memory provider

### Requirement: The limits of this substrate are stated, not implied
This capability provides **abandon-and-inspect**, not the full crash-safety simulation `ARCHITECTURE.md` §8.1 describes. Killing an engine at every persisted checkpoint and restarting it requires a persisted operation queue, which does not exist yet. The documentation SHALL say so plainly.

Describing a foundation as a finished building is how a project ends up believing it has a guarantee it never built.

#### Scenario: The documented scope matches what exists
- **WHEN** a reader consults this capability's documentation
- **THEN** it states that checkpoint-level crash-and-restart simulation arrives with the persisted queue, and does not claim §8.1's full machinery is complete

