## ADDED Requirements

### Requirement: Large comparisons and continuous result navigation
Default directory scans SHALL continue beyond 125,000 entries per side. Explicit positive entry limits and existing safety bounds SHALL still prevent unsafe application of partial observations. Core SHALL provide bounded random access over all results, differences or issues with counts independent of the requested offset. Desktop sync SHALL use continuous virtual scrolling with bounded rows.

#### Scenario: Scan beyond the former cutoff
- **WHEN** a readable flat folder has 125,001 entries and no explicit limit
- **THEN** the scan completes and the last result is addressable

#### Scenario: Inspect sparse results
- **WHEN** a user filters to differences or issues
- **THEN** the filtered results span the full scan, the offset addresses matching rows, and preview still covers all proposed operations

#### Scenario: Scroll a large result
- **WHEN** the user scrolls or jumps to the end of the desktop sync list
- **THEN** Helm renders a bounded window including the last entry without page controls or stale responses replacing the current window
