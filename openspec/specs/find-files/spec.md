# find-files Specification

## Purpose
TBD - created by archiving change phase-6-find-files. Update Purpose after archive.
## Requirements
### Requirement: Find walks any VFS location recursively
The system SHALL provide a FindEngine that recursively enumerates descendants of a caller-supplied root `VPath` using `VfsProvider::list` on each directory. The walk MUST be VFS-generic (local, archive, remote providers that support list). Symlink directories MUST NOT be recursed into. The search MUST honor an explicit cancel and MUST surface listing-style enumeration phase / completion for deadlines without blocking the caller on `start`.

#### Scenario: Name match under nested dirs
- **WHEN** a FakeVfs tree contains `a/b/target.txt` and find starts with root `/` and name pattern `target.txt`
- **THEN** the results window includes that path (or equivalent row naming the hit)

#### Scenario: Cancel stops further enumeration
- **WHEN** a find session is cancelled mid-walk
- **THEN** no further hits are appended after cancel is observed and the session reports complete or cancelled completion state

#### Scenario: Symlink directories are not descended
- **WHEN** the tree has a directory symlink pointing at another directory with matching files
- **THEN** find does not report those matches via descending the symlink

### Requirement: Name patterns use quick-filter semantics
Name matching SHALL support case-insensitive substring match when the pattern has no wildcards, and `*` / `?` glob matching against the entry name otherwise, matching panel quick-filter semantics. An empty name pattern combined with a content pattern SHALL match all regular files for content scanning. Directories MAY be included for name-only matches; content search applies only to readable non-directory files.

#### Scenario: Glob name match
- **WHEN** find runs with name pattern `*.rs`
- **THEN** only entries whose names match the glob appear as name hits

#### Scenario: Substring name match
- **WHEN** find runs with name pattern `readme` (no wildcards)
- **THEN** entries whose names contain `readme` case-insensitively are hits

### Requirement: Optional content search is chunked
When a content pattern is provided, FindEngine SHALL open matching candidate files via `VfsProvider::read` and scan with incremental `ReadHandle::read` chunks, using overlap sufficient to detect matches that span chunk boundaries. The find path MUST NOT load an entire file into memory via `read_to_end` (or equivalent). Content matching for MVP is a UTF-8 substring search (lossy decode of bytes is acceptable).

#### Scenario: Content hit
- **WHEN** a file's contents contain the needle and name/content filters select it
- **THEN** the file appears in find results

#### Scenario: Match across chunk boundary
- **WHEN** a needle straddles two consecutive read chunks
- **THEN** the file is still reported as a content hit

#### Scenario: Large file not fully buffered
- **WHEN** content search runs against a multi-chunk file
- **THEN** the implementation reads via bounded buffers only (verified by unit test / code contract, not wall-clock)

### Requirement: Results expose a virtual listing window
Find results SHALL be queryable through a bounded window API returning `WindowResult` (rows, total, generation, complete, enumeration_phase). Frontends and CLI MUST be able to page results without receiving an unbounded dump. Rows MUST identify the hit sufficiently to jump (path and display name at minimum).

#### Scenario: Window pages results
- **WHEN** more hits exist than the requested window length
- **THEN** `query_window(0, n)` returns at most `n` rows and a total reflecting known hits

#### Scenario: Streaming updates generation or total
- **WHEN** hits arrive while a session is still running
- **THEN** subsequent window queries reflect newly appended hits and eventual completion

### Requirement: Jump and feed-to-listbox
The system SHALL support jumping from a result to the hit's location in the active pane (navigate to parent directory and place cursor on the file when present). The system SHALL support feed-to-listbox: selecting result hits whose parent directory equals the active pane's current path. Hits outside the current directory remain listed for jump but are not required to become selected in MVP.

#### Scenario: Jump opens parent
- **WHEN** find.jump is invoked on a hit `dir/file.txt` with the active pane on another path
- **THEN** the active pane path becomes `dir` and the cursor targets `file.txt` when listed

#### Scenario: Feed selects same-directory hits
- **WHEN** feed-to-listbox runs and some hits share the active pane directory
- **THEN** those entries are selected in the pane selection model

### Requirement: helm-cli drives find end-to-end
`helm-cli` SHALL expose a find product path (dedicated `find` subcommand and/or workspace `exec find.start`) that runs against a real or FakeVfs-backed workspace and prints or queries domain results. A fixture-backed e2e script MUST prove name and content search plus at least one of cancel, jump, or feed-to-listbox.

#### Scenario: CLI name find
- **WHEN** `helm-cli find` (or workspace exec) runs with a name pattern against a fixture tree
- **THEN** the expected hit path appears in the domain output / window query

#### Scenario: CLI content find
- **WHEN** find runs with a content pattern against a fixture file containing that text
- **THEN** that file is reported as a hit

