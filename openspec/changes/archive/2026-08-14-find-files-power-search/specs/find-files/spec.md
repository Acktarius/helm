# find-files delta — power search

## MODIFIED Requirements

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
When a content pattern is provided, FindEngine SHALL open matching candidate files via `VfsProvider::read` and scan with incremental `ReadHandle::read` chunks, using overlap sufficient to detect matches that span chunk boundaries. The find path MUST NOT load an entire file into memory via `read_to_end` (or equivalent). Content matching is a byte-substring search, case-insensitive (ASCII folding) by default; `find.start` SHALL accept `match_case` (exact bytes) and `whole_words` (matched bytes must not be flanked by ASCII alphanumeric or `_`; stream edges count as boundaries) flags for content.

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

## ADDED Requirements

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
The find session SHALL count every entry visited by the walk and expose the count so frontends can render honest progress. The `Query::Find` result SHALL carry `scanned` alongside the window and find cursor.

#### Scenario: Scanned count reflects the walk
- **WHEN** a find over a fixture tree completes
- **THEN** the query result's `scanned` equals the number of entries the walk visited
