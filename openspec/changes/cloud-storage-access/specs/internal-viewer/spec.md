## MODIFIED Requirements

### Requirement: Viewer opens any readable VFS path without full-file load
The system SHALL provide a ViewerSession that opens a caller-supplied file
`VPath` via `VfsProvider::metadata` and `VfsProvider::read`. All product-path
reads MUST use incremental `ReadHandle::read` with bounded buffers. The viewer
MUST NOT load an entire file into memory via `read_to_end` (or equivalent) on
the product path. Opening a directory or unreadable path MUST return a typed
error. Opening a file whose availability is online-only without `download = true`
MUST return a typed confirmation request carrying the file's logical size,
MUST NOT read the file, and MUST leave no session active. Opening it with
`download = true` SHALL proceed as for any readable file, with the read
cancellable from the viewer.

#### Scenario: Open small text file
- **WHEN** `view.open` targets a readable regular file with UTF-8 text
- **THEN** a viewer session is active and a window query returns text rows

#### Scenario: Large file uses bounded buffers
- **WHEN** the viewer opens a multi-gigabyte FakeVfs declared-size file
- **THEN** window queries succeed while only bounded chunk/window buffers are
  allocated (verified by unit test / code contract, not wall-clock)

#### Scenario: Directory open is refused
- **WHEN** `view.open` targets a directory
- **THEN** a typed error is returned and no session remains active

#### Scenario: Online-only file asks before reading
- **WHEN** `view.open` targets an online-only FakeVfs file without `download = true`
- **THEN** a typed confirmation request with the file size is returned, no read
  is recorded, and no session remains active

#### Scenario: Confirmed online-only open reads
- **WHEN** `view.open` targets the same file with `download = true`
- **THEN** a viewer session is active and a window query returns content
