## ADDED Requirements

### Requirement: Find optionally searches inside supported archives with safety bounds
`FindCriteria` SHALL accept `search_archives: bool` (default `false`) and `max_archive_depth: u8` (default `2`). When `search_archives` is `false`, Find MUST NOT sniff or open archive files. When `true`, Find SHALL inspect supported allowlisted archives (`.zip`, `.tar`, `.tar.gz`, `.tgz`, `.7z`, and feature-gated `.rar` confirmed by magic bytes) up to `max_archive_depth`, matching member names, sizes, timestamps, and optional chunked member content. Untrusted-archive safety caps (per-member and per-archive uncompressed byte limits and nesting depth) MUST be enforced, cancellation MUST halt decompression at bounded chunk boundaries, and corrupt, encrypted, or cap-truncated archives MUST be counted truthfully in Find's coverage summary without panicking.

#### Scenario: Name and content match inside a zip archive
- **WHEN** `find.start` runs with `search_archives = true`, name pattern `*.toml`, and content `"port = 8080"` over a directory containing `bundle.zip` with member `conf/app.toml` containing `"port = 8080"`
- **THEN** Find emits a hit for `bundle.zip/conf/app.toml` and `find.jump` mounts `bundle.zip` and places the cursor on `conf/app.toml`

#### Scenario: Disabled search_archives performs zero archive inspection
- **WHEN** `find.start` runs with `search_archives = false` over a directory containing `bundle.zip`
- **THEN** `bundle.zip` is matched only as an ordinary file and its internal members are not opened or emitted

#### Scenario: Corrupt or encrypted archive is reported in coverage without crashing
- **WHEN** `find.start` runs with `search_archives = true` over a directory containing a valid zip and a truncated/encrypted zip
- **THEN** hits from the valid zip are returned, the problem archive is counted in skipped-archive coverage, and no panic occurs
