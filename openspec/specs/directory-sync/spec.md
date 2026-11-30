# directory-sync Specification

## Purpose
Provides staged recursive directory comparison and explicitly previewed synchronization (`sync.start`, `sync.apply`) backed by bounded windows and queued `helm-ops` jobs.

## Requirements

### Requirement: Recursive sync compare is read-only, bounded, and truthful about equality
Helm SHALL expose `sync.start` to recursively compare left and right pane roots (with optional `subdirs`, `by_content`, `ignore_date`, `asymmetric`, `timestamp_tolerance_secs`, and wildcard `filter` options). The scan MUST run off the listing path, support cancellation, and expose results via bounded window queries (`Query::SyncWindow`). Every compared relative path SHALL be classified explicitly as `LeftOnly`, `RightOnly`, `LeftNewer`, `RightNewer`, `MetadataDiffers`, `ContentDiffers`, `EqualContent`, `EqualMetadata`, `TypeConflict`, or `Unreadable`. Metadata-only equality MUST be distinguished from content-verified equality.

#### Scenario: Metadata compare distinguishes equal metadata from content verification
- **WHEN** `sync.start` runs with `by_content = false` on two files with identical size and mtime
- **THEN** the entry is classified as `EqualMetadata`, not `EqualContent`

#### Scenario: Content compare detects same-size same-mtime divergence
- **WHEN** `sync.start` runs with `by_content = true` on two files with identical size and mtime but different bytes
- **THEN** the entry is classified as `ContentDiffers`

#### Scenario: Unreadable subdirectory is surfaced explicitly
- **WHEN** the right root contains an unreadable directory during `sync.start`
- **THEN** that subtree is recorded as `Unreadable` and the scan completes truthfully without silently omitting it

### Requirement: Sync apply requires an explicit reviewed preview and never deletes after partial scans
Before any file mutation, Helm SHALL compute a `SyncPlanPreview` containing exact copy, overwrite, delete, and unreadable-skip counts, known byte totals, and a `plan_digest`. `sync.apply` MUST require that `plan_digest` and execute every approved copy or deletion through ordinary `helm-ops` jobs honoring `ConflictPolicy` and cancellation. If the comparison scan was cancelled, truncated, or encountered unreadable entries on the source side, asymmetric deletions MUST be refused for affected paths.

#### Scenario: Approved sync plan executes through the operation engine
- **WHEN** `sync.apply` is invoked with the current `plan_digest` after reviewing a clean compare
- **THEN** only the approved copy/delete actions are submitted as ordinary queued engine jobs and unselected/skipped differences remain untouched

#### Scenario: Partial or errored scan blocks asymmetric deletions
- **WHEN** an asymmetric sync compare encountered an unreadable source directory or was cancelled early and the user attempts `sync.apply` with right-side deletions enabled
- **THEN** Helm refuses to delete unmatched right-side items in affected paths and reports the safety reason
