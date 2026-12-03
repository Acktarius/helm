## MODIFIED Requirements

### Requirement: Local provider lists real directories
`helm_vfs::local::LocalProvider` SHALL implement `VfsProvider` over a root `PathBuf`, streaming directory entries with metadata taken from the directory enumeration itself (on Linux an `lstat` per entry, fanned out across a bounded worker pool because it dominates the cost of a large listing; on Windows the attributes, size and times the directory query already returns), with no *second* stat beyond symlink-target resolution, declaring `list`, `metadata`, and `watch` in its capabilities.

#### Scenario: Temp dir listed through the trait
- **WHEN** a test creates files and subdirectories in a temp dir and calls `list` through the `VfsProvider` trait
- **THEN** every created entry is yielded with correct name, file type, and size

#### Scenario: Enumeration streams
- **WHEN** `list` is called on a large directory
- **THEN** entries are yielded incrementally from the `ListingStream` without materializing the full directory first

## ADDED Requirements

### Requirement: Windows listings read directories in bulk
On Windows the local provider SHALL enumerate a directory with bulk directory queries that each return many entries (a buffer of about 1 MiB), SHALL NOT request 8.3 short names, and SHALL NOT issue a per-entry metadata request except to resolve a symlink's target kind. Each yielded entry MUST match what entry-by-entry enumeration of the same directory yields: name, file type (a symlink is a reparse point whose tag is a name surrogate; directory and file otherwise from the directory attribute), target kind, hidden flag, size and modification time. Entry order remains the filesystem's enumeration order.

#### Scenario: Large directory needs few queries
- **WHEN** a Windows test lists a directory of 5,000 entries through the bulk reader with its production buffer
- **THEN** all 5,000 entries are returned using at most one directory query per 256 entries plus one final query (the filesystem decides how many entries fit in each query, so the exact count varies by volume)

#### Scenario: Non-directory path fails synchronously
- **WHEN** `list` is called on a path that is a regular file on Windows
- **THEN** `list` returns the not-a-directory error itself and does not fall back to entry-by-entry enumeration

#### Scenario: Results match entry-by-entry enumeration
- **WHEN** a Windows directory holds files, subdirectories, a hidden entry, a file symlink, a directory symlink, a broken symlink, a junction, Unicode and long names, and more entries than one small test buffer holds
- **THEN** `list` yields the same set of entries with identical name, file type, target kind, hidden flag, size and modification time as entry-by-entry enumeration

#### Scenario: Unopenable directory fails synchronously
- **WHEN** `list` is called on a path that does not exist on Windows
- **THEN** `list` returns the not-found error itself rather than an empty or failing stream

### Requirement: Windows bulk listing falls back on refusing filesystems
When a filesystem refuses the first bulk directory query as unsupported (invalid parameter, not supported, or invalid function), the local provider SHALL list that directory with entry-by-entry enumeration instead of failing. Any other error SHALL be reported as it is today.

#### Scenario: Unsupported query falls back
- **WHEN** the first bulk query for a directory fails with an unsupported-query error
- **THEN** the directory is listed through entry-by-entry enumeration and its entries are yielded normally

#### Scenario: Other errors are not masked
- **WHEN** the first bulk query fails with access denied
- **THEN** the error is reported and no fallback enumeration is attempted
