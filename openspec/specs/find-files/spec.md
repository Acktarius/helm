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
Name matching SHALL default to case-insensitive substring match when the pattern has no wildcards, and `*` / `?` glob matching against the entry name otherwise, matching panel quick-filter semantics. The pattern SHALL support `;`-separated alternatives with OR semantics. `find.start` SHALL accept a `match_case` flag (case-sensitive matching) and a `regex` flag (each `;`-part is a regular expression matched substring-style against the original display name). An invalid regex SHALL fail `find.start` immediately with a typed invalid-arguments error — no worker starts. An empty name pattern combined with a content pattern SHALL match all regular files for content scanning. Directories MAY be included for name-only matches; content search applies only to readable non-directory files.

#### Scenario: Glob name match
- **WHEN** find runs with name pattern `*.rs`
- **THEN** only entries whose names match the glob appear as name hits

#### Scenario: Multi-pattern alternatives
- **WHEN** find runs with name pattern `*.rs; README*`
- **THEN** entries matching either alternative appear as hits

#### Scenario: Case-sensitive name match
- **WHEN** find runs with name pattern `Alpha` and `match_case: true` over entries `alpha.txt` and `Alpha.txt`
- **THEN** only `Alpha.txt` is a hit

#### Scenario: Regex name match
- **WHEN** find runs with `regex: true` and name pattern `report-\d+\.log`
- **THEN** only entries whose names match the regex appear as hits

#### Scenario: Invalid regex fails start
- **WHEN** find starts with `regex: true` and an unparseable name pattern
- **THEN** `find.start` returns a typed invalid-arguments error naming the pattern and no session replaces a running one

### Requirement: Optional content search is chunked
When a content pattern is provided, FindEngine SHALL open matching candidate files via `VfsProvider::read` and scan with incremental `ReadHandle::read` chunks, using overlap sufficient to detect matches that span chunk boundaries. The find path MUST NOT load an entire file into memory via `read_to_end` (or equivalent). Content matching is a byte-substring search, case-insensitive (ASCII folding) by default; `find.start` SHALL accept `match_case` (exact bytes) and `whole_words` (matched bytes must not be flanked by ASCII alphanumeric or `_`; stream edges count as boundaries) flags for content. A file with a NUL byte in its first 8 KiB is binary: it SHALL NOT be a content hit, and scanning SHALL stop once that NUL is read. Name-only matches are unaffected.

#### Scenario: Binary file skipped
- **WHEN** content search runs and a file holding the needle has a NUL byte in its first 8 KiB
- **THEN** that file is not a content hit and is not read past the chunk holding the NUL

#### Scenario: Content hit
- **WHEN** a file's contents contain the needle and name/content filters select it
- **THEN** the file appears in find results

#### Scenario: Match across chunk boundary
- **WHEN** a needle straddles two consecutive read chunks
- **THEN** the file is still reported as a content hit

#### Scenario: Whole-word match
- **WHEN** content search runs with `whole_words: true` and needle `log`
- **THEN** a file containing `catalog` is not a hit and a file containing `log rotate` is a hit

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
The system SHALL support jumping from a result to the hit's location in the active pane (navigate to parent directory and place cursor on the file when present). The system SHALL support feed-to-listbox: the active tab enters a **find-results mode** — a flat virtual listing of all hits served through the ordinary bounded window query, overlaying the tab's real directory session, which MUST stay alive underneath. In find-results mode: cursor movement and path-producing reads (`chosen_paths`, cursor path) SHALL resolve against the find hit table (full paths, no basename join); entering a directory hit SHALL navigate into it; entering a file hit SHALL behave like jump; any navigation SHALL exit the mode back to the underlying directory. Selection, sort, and quick-filter commands SHALL be no-ops over the overlay (the listing beneath is never contaminated). A fed tab SHALL persist as its real directory. `find.feed_to_listbox` without a live session SHALL report `NoFindSession`.

#### Scenario: Jump opens parent
- **WHEN** find.jump is invoked on a hit `dir/file.txt` with the active pane on another path
- **THEN** the active pane path becomes `dir` and the cursor targets `file.txt` when listed

#### Scenario: Feed shows all hits in the pane
- **WHEN** feed-to-listbox runs with hits across several directories
- **THEN** the active pane lists every hit as a row, the pane chrome reports find-results mode, and a window query on the fed tab returns the hit rows

#### Scenario: Navigation exits the overlay
- **WHEN** the user navigates (enter a directory hit, parent, breadcrumb) from a fed pane
- **THEN** the tab returns to its underlying directory listing with that listing's state intact

#### Scenario: File commands act on the cursor hit
- **WHEN** a file command resolves chosen paths in a fed pane
- **THEN** it receives the cursor hit's full path, not a basename joined to the tab's directory

#### Scenario: Feed without a session is a typed error
- **WHEN** feed-to-listbox runs with no live find session
- **THEN** it fails with `NoFindSession`

### Requirement: helm-cli drives find end-to-end
`helm-cli` SHALL expose a find product path (dedicated `find` subcommand and/or workspace `exec find.start`) that runs against a real or FakeVfs-backed workspace and prints or queries domain results. The `find` subcommand SHALL expose flags for every engine filter (`--match-case`, `--regex`, `--whole-words`, `--target`, `--min-size`, `--max-size`, `--modified-within-days`, `--max-depth`), omitting them from the wire args when unused, and SHALL print the scanned count in its summary. A fixture-backed e2e MUST prove name and content search plus at least one of cancel, jump, or feed-to-listbox, and MUST drive at least regex, size, depth, and match-case filters through the real binary.

#### Scenario: CLI name find
- **WHEN** `helm-cli find` (or workspace exec) runs with a name pattern against a fixture tree
- **THEN** the expected hit path appears in the domain output / window query

#### Scenario: CLI content find
- **WHEN** find runs with a content pattern against a fixture file containing that text
- **THEN** that file is reported as a hit

#### Scenario: CLI regex find
- **WHEN** `helm-cli find --regex --name 'report-\d+\.log'` runs against a fixture tree
- **THEN** only regex-matching paths are reported as hits

### Requirement: Find filters by type, size, date, and depth
`find.start` SHALL accept optional filters applied after the name match: `target` (`all` default, `files`, `dirs`), `size_min` / `size_max` in bytes (setting either restricts results to files — directory sizes are filesystem implementation details), `modified_within_days` (converted to an mtime lower bound at start; entries with no mtime are excluded whenever a date filter is set), and `max_depth` (root's own entries are depth 0; `0` matches root entries only; omitted = unlimited). Symlink-directory policy is unchanged.

#### Scenario: Files-only target
- **WHEN** find runs with `target: "files"` over a tree with matching dirs and files
- **THEN** only files appear as hits

#### Scenario: Size range selects files only
- **WHEN** find runs with `size_min`/`size_max` over files and directories
- **THEN** only files whose size lies within the inclusive range appear; directories never match a size filter

#### Scenario: Depth cap
- **WHEN** find runs with `max_depth: 0` over a nested tree
- **THEN** only the root's own entries can appear as hits

#### Scenario: Mtime-less entries excluded under a date filter
- **WHEN** find runs with `modified_within_days` and an entry has no mtime
- **THEN** that entry is excluded

### Requirement: Stop halts the walk but keeps results
The system SHALL provide `find.stop`, which signals the worker to finish (same cancel observation points as `find.cancel`) while KEEPING the session and its accumulated hits queryable. `find.cancel` continues to drop the session entirely. `find.stop` with no live session SHALL report `NoFindSession`.

#### Scenario: Stop preserves hits
- **WHEN** a find is running, hits have accumulated, and `find.stop` executes
- **THEN** the walk finishes and subsequent window queries still return the accumulated hits

#### Scenario: Cancel drops the session
- **WHEN** `find.cancel` executes on a live session
- **THEN** the session is dropped and further find window queries report `NoFindSession`

### Requirement: Find reports scanned-entry progress
The find session SHALL count every entry visited by the walk and expose the count so frontends can render honest progress. The session SHALL also expose the directory currently being listed while the walk runs (none once settled). The `Query::Find` result SHALL carry `scanned` and `current_dir` alongside the window and find cursor.

#### Scenario: Scanned count reflects the walk
- **WHEN** a find over a fixture tree completes
- **THEN** the query result's `scanned` equals the number of entries the walk visited

#### Scenario: Current directory while walking
- **WHEN** a find is mid-walk
- **THEN** the query result's `current_dir` names the directory being listed, and it is absent once the walk settles

