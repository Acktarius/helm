## MODIFIED Requirements

### Requirement: Publish is atomic on a real filesystem
`LocalProvider` SHALL make a destination observable only when its content is complete, by writing to a temporary on the **same filesystem** as the destination and renaming into place. A temporary left by an abandoned write MUST NOT be observable as an ordinary entry at the destination's name. When the caller requested no-replace, the rename SHALL NOT replace an existing entry, using the platform's no-replace rename where one exists. File data SHALL NOT be forced to stable storage before the rename; the streaming path and every fast-copy mechanism behave alike in this.

Choosing the temporary's location is precisely why this obligation belongs to the provider: a rename is only atomic within a filesystem, and only the provider knows where the destination actually lives.

#### Scenario: An abandoned write leaves no file at the destination
- **WHEN** a write is abandoned partway
- **THEN** the destination path does not exist

#### Scenario: Overwriting preserves the original until completion
- **WHEN** a write replacing an existing file fails partway
- **THEN** the original file is still present with its original content

#### Scenario: An occupied destination is reported at publish
- **WHEN** a write that requested no-replace completes after a file appeared at its destination
- **THEN** the provider reports the occupied outcome, the existing file keeps its content, and the temporary is gone

### Requirement: Local fast copy via platform mechanisms
`LocalProvider` SHALL implement the fast-copy operation using in-kernel platform
mechanisms — `copy_file_range` on Linux (attempting reflink first on capable
same-filesystem targets), `clonefile`/`copyfile` on macOS, `CopyFileExW` on
Windows — executed in bounded segments into the staged artefact, and SHALL report
which mechanism ran so measurements can name it. On Windows, a file no larger than a
measured cut-over on a local fixed drive MAY instead be copied by plain read and write
into the same staged artefact, because per-file setup of the kernel mechanism costs
more than it saves for small files; the report then names that mechanism honestly.
Network paths keep the kernel mechanism at every size. Cross-device conditions (EXDEV)
and any runtime fast-path failure surface as a typed fallback signal, not as an
item error.

#### Scenario: Same-filesystem copy uses the kernel path
- **WHEN** a large file is fast-copied within one local filesystem
- **THEN** the copy completes via the platform mechanism into the staged artefact and the mechanism used is reported

#### Scenario: Cross-device falls back without error
- **WHEN** a fast copy hits a cross-device boundary (EXDEV) mid-negotiation
- **THEN** the operation reports the typed fallback signal and no error is recorded against the item

#### Scenario: A small local file on Windows is copied by read and write
- **WHEN** a file at or below the cut-over is fast-copied between local fixed-drive paths on Windows
- **THEN** it is written through the staged artefact and published atomically, the reported mechanism is read-and-write, and a file one byte larger is reported as the kernel mechanism

## ADDED Requirements

### Requirement: Local provider runs independent items in parallel
`LocalProvider` SHALL report a parallel width greater than one, so independent local items of one job may run concurrently, and SHALL keep every publish obligation under that concurrency.

#### Scenario: Local provider reports parallel width
- **WHEN** a caller asks a `LocalProvider` how many independent items may run concurrently
- **THEN** it reports a width greater than one
