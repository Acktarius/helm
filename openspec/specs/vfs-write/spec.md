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
A provider MUST NOT make a destination observable at its final name until its content is complete and flushed from the writer's own buffers. Durability of a just-published destination against power loss is not part of this obligation: a provider is not required to force file data to stable storage before publishing, matching the platform's native copy tools. An abandoned or failed write MUST leave no file at the final name. The mechanism belongs to the provider — only it knows where a same-filesystem temporary lives, and an archive or remote provider will honour the same promise by entirely different means.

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

#### Scenario: A completed write survives the writer's process ending
- **WHEN** a write handle completes successfully and the writing process then ends without further calls
- **THEN** another process reading the destination sees the full content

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

### Requirement: A caller may tag a write so its staging artefact can be found again
`WriteOptions` SHALL carry an optional caller-supplied staging tag. A provider that stages a write SHALL incorporate the tag into the artefact it creates, so that an artefact can later be identified from the tag and destination alone.

A provider that does not stage SHALL accept the tag and ignore it.

The existing contract makes a staging artefact deliberately invisible: it is hidden from the provider's own `list` (ADR-0014) and its name is not derived from the destination. That is correct for every case except one — a process killed without unwinding, whose leftovers nothing in the system can then observe. The tag is the minimum addition that makes that one case addressable without leaking the provider's naming scheme to its callers.

#### Scenario: A tagged write behaves identically to an untagged one
- **WHEN** a write is performed with a staging tag supplied
- **THEN** the published result is byte-for-byte what an untagged write would produce, and the tag is not observable at the destination

#### Scenario: A non-staging provider accepts the tag
- **WHEN** a provider that publishes without staging receives a write carrying a tag
- **THEN** the write succeeds and the tag has no effect

### Requirement: A provider can discard an incomplete write it was told to expect
`VfsProvider` SHALL offer an operation that discards any incomplete write for a given destination and staging tag, removing whatever artefact the provider would have created for it. The default implementation SHALL do nothing, since a provider that does not stage has nothing to discard.

The operation SHALL be safe to call when no such artefact exists, and SHALL NOT disturb any artefact that does not match the given tag.

This is the hook ADR-0014 anticipated when it recorded that the operation queue "is the component that will know a write was ever in flight". Keeping the removal inside the provider is ADR-0012's argument unchanged: an engine that recognised staging names by prefix would be an engine holding a recipe that the next provider does not follow.

#### Scenario: An artefact left by an interrupted write is removed
- **WHEN** a tagged write is interrupted without unwinding, and the discard operation is later called with the same destination and tag
- **THEN** the artefact is gone and the destination's parent contains no leftover entry

#### Scenario: Discarding what is not there is not an error
- **WHEN** the discard operation is called for a destination and tag with no artefact
- **THEN** it succeeds and changes nothing

#### Scenario: A different tag's artefact is left alone
- **WHEN** two tagged writes are in flight in one directory and the discard operation is called for one of the tags
- **THEN** only that tag's artefact is removed and the other write completes normally

#### Scenario: The conformance suite covers what is observable through the trait
- **WHEN** the write conformance suite runs against every provider
- **THEN** it exercises tagged writes and the discard operation for the properties any caller can see — a tag changing nothing about the published result, discarding what is not there succeeding, discarding never touching published content, and discarding one tag leaving a concurrent write under another tag able to publish

#### Scenario: Removal itself is proven at the medium, not through the trait
- **WHEN** a provider's discard operation is made to do nothing at all
- **THEN** a test that reads the medium directly fails — because a staging artefact is invisible through the trait by obligation, so no suite parameterised over the trait can observe one surviving, and a claim about removal proven only there would be proven nowhere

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

### Requirement: A caller can forbid publication from replacing an entry
A caller SHALL be able to request that publishing a write must not replace an entry already at the destination; without that request, publication replaces an existing file as it does today. When no-replace was requested and the destination is occupied at the moment of publication, the provider SHALL NOT publish, SHALL leave the existing entry untouched, SHALL remove its staged artefact, and SHALL report the typed already-exists outcome, distinguishable from every other failure; a caller that needs the occupant's kind or size reads its metadata. The check and the publication SHALL be a single step as far as the platform allows, so an entry created while the write was in progress is never silently replaced. The same obligation applies to fast-copy publication.

#### Scenario: An entry created during the write is reported, not replaced
- **WHEN** a write that requested no-replace is in progress and another writer creates a file at its destination before it completes
- **THEN** completion reports the typed occupied outcome, the other writer's file is unchanged, and no staged artefact remains

#### Scenario: Replacement publishes atomically
- **WHEN** a write that did not request no-replace completes over an existing file
- **THEN** the destination holds the new content in full and was never observable in an intermediate state

### Requirement: Providers advertise how many items may run in parallel
A provider SHALL report how many independent item operations a caller may run against it concurrently. The default SHALL be one. A provider that reports more than one SHALL satisfy every write-side obligation for concurrent writes to distinct destinations, including destinations in the same directory. A composite provider SHALL report, for a given source and destination, no more than the smaller of what its constituents report.

#### Scenario: Concurrent writes to one directory all publish
- **WHEN** a provider reporting a parallel width above one receives that many concurrent writes to distinct names in one directory
- **THEN** every destination is published with its full content and no staging artefact remains

#### Scenario: Unspecified providers stay serial
- **WHEN** a provider does not state a parallel width
- **THEN** it reports one

### Requirement: Providers declare and implement optional attribute mutation
`VfsCapabilities` SHALL declare supported attribute mutations (`set_mtime`, `set_windows_attrs`, `set_posix_mode`), and `VfsProvider::set_attributes` SHALL default to returning `VfsError::Unsupported`. `LocalProvider` SHALL implement platform-appropriate timestamp and flag/mode updates; `SftpProvider` SHALL implement `mtime` and POSIX mode updates; archive providers SHALL return `VfsError::Unsupported`.

#### Scenario: LocalProvider sets modification time and platform flags
- **WHEN** `LocalProvider::set_attributes` updates `mtime` on a local file
- **THEN** a subsequent `stat` returns the updated modification time
