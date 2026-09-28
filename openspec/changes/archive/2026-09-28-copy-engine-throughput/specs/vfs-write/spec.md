## MODIFIED Requirements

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

## ADDED Requirements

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
