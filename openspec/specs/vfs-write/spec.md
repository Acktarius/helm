# vfs-write Specification

## Purpose
TBD - created by archiving change phase-3a-i-write-path-harness. Update Purpose after archive.
## Requirements
### Requirement: Write and read are streaming handles
`VfsProvider::write` SHALL return a handle accepting bytes incrementally and `read` SHALL return a handle yielding them incrementally, rather than either transferring a whole file in one call. A file operation must be interruptible mid-file and must report progress, neither of which a single blocking call can express.

#### Scenario: A large write proceeds incrementally
- **WHEN** a caller writes a payload larger than any internal buffer through a write handle
- **THEN** the bytes are accepted across multiple operations and the completed file contains exactly the bytes offered, in order

#### Scenario: A read yields the written bytes
- **WHEN** a file written through a write handle is read back through a read handle
- **THEN** the bytes read equal the bytes written, byte for byte

### Requirement: A destination is never observable before it is complete
A provider MUST NOT make a destination observable at its final name until its content is complete and flushed. An abandoned or failed write MUST leave no file at the final name. The mechanism belongs to the provider — only it knows where a same-filesystem temporary lives, and an archive or remote provider will honour the same promise by entirely different means.

This is `ARCHITECTURE.md` §8.5's data-safety invariant, stated as a provider obligation so that every present and future provider inherits the guarantee rather than an implementation recipe.

#### Scenario: A partially written file is not visible at its final name
- **WHEN** a write handle accepts some bytes and is then abandoned without completing
- **THEN** no entry exists at the destination path, and any temporary the provider used is not left behind under a name a listing would show

#### Scenario: A failed write leaves the previous content intact
- **WHEN** a write to an existing path fails partway
- **THEN** reading that path still yields the original content, not a truncated or mixed result

#### Scenario: Completion publishes atomically
- **WHEN** a write handle completes successfully
- **THEN** the destination is observable with its full content, never in an intermediate state

### Requirement: Capability flags are obligations
`Capabilities` SHALL report honestly what a provider implements, and a provider that cannot satisfy the atomic-publish requirement MUST report that fact rather than let callers assume it. A caller MUST be able to distinguish "this provider cannot do this" from "this attempt failed".

#### Scenario: An unimplemented operation is refused, not faked
- **WHEN** a caller invokes an operation whose capability flag is false
- **THEN** the call returns `VfsError::Unsupported` and performs no partial work

#### Scenario: Declared capabilities match behaviour
- **WHEN** the conformance suite runs against a provider
- **THEN** every operation whose capability flag is true succeeds on a valid input, and every flag that is false has its operation refused

### Requirement: Directory creation, deletion and rename semantics are specified
`mkdir` SHALL create a single directory and fail if the parent is absent or the path exists. `delete` SHALL honour both `DeleteMode`s — refusing a non-empty directory in the non-recursive mode, removing a tree in the recursive one. `rename` SHALL move an entry within the provider, and its behaviour when the destination exists SHALL be specified rather than left to the underlying platform.

#### Scenario: mkdir refuses an existing path
- **WHEN** `mkdir` targets a path that already exists
- **THEN** it returns a typed error and does not disturb the existing entry

#### Scenario: Non-recursive delete refuses a populated directory
- **WHEN** `delete` runs in non-recursive mode against a directory containing entries
- **THEN** it returns a typed error and the directory and its contents remain

#### Scenario: Recursive delete removes the tree
- **WHEN** `delete` runs in recursive mode against a populated directory
- **THEN** the directory and everything beneath it are gone

#### Scenario: Rename across an existing destination behaves as specified
- **WHEN** `rename` targets a destination that already exists
- **THEN** the provider behaves as its documented contract states, identically across implementations, rather than inheriting differing platform defaults

### Requirement: One conformance suite covers every implementation
The write-side contract SHALL be verified by a **single suite parameterised over a provider**, executed against every implementation, rather than by per-provider test sets. A semantic that one provider implements differently from another would otherwise produce an engine that passes every in-memory test and corrupts real files — a defect that survives longest precisely because the fast tests stay green.

Where a behaviour genuinely differs by platform, the suite SHALL encode the expected difference rather than omit the case.

#### Scenario: Both providers run the same suite
- **WHEN** the conformance suite runs
- **THEN** it executes against the in-memory provider and the real-filesystem provider, and a divergence in any covered semantic fails it

#### Scenario: A provider that diverges is caught
- **WHEN** one provider's implementation of a covered semantic is changed to differ from the contract
- **THEN** the conformance suite fails for that provider

