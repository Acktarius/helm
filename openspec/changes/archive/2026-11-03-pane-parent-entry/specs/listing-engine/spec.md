## ADDED Requirements

### Requirement: The active view pins a parent entry for non-root directories
When the listed directory has a parent, the active view SHALL expose a parent
entry as view index 0, ahead of the sort, and SHALL keep it there regardless of
the active sort key or direction. The entry SHALL be produced by the view, not
stored in the columnar table: it SHALL hold no `EntryId`, SHALL NOT be created,
removed or reordered by watch patching, and SHALL survive a `Rescan` without
re-resolution. The active filter SHALL NOT remove it. `WindowResult::total`
SHALL count content entries only, excluding the parent entry, so a caller's item
count stays comparable to what the provider enumerated. Whether a directory has
a parent SHALL be answered through the provider abstraction, not by inspecting
the path string, so archive, network and virtual roots each answer for
themselves. Like every other row the table emits, the parent entry SHALL be
selection-neutral, and the session layer above SHALL remain authoritative for
cursor and selection decoration.

#### Scenario: Parent entry leads the view under any sort
- **WHEN** a non-root directory is listed and the sort key or direction is changed
- **THEN** the parent entry remains at view index 0 and the content entries reorder beneath it

#### Scenario: Root directories have no parent entry
- **WHEN** the listed directory is a root for its provider
- **THEN** the view contains content entries only and no parent entry

#### Scenario: The filter narrows content but never removes the way out
- **WHEN** a substring filter is applied that matches no content entry
- **THEN** the view still contains the parent entry at index 0 and reports a content total of zero

#### Scenario: Totals exclude the parent entry
- **WHEN** a non-root directory containing nine entries is listed
- **THEN** `WindowResult::total` reports nine and the window's rows include the parent entry in addition to them

#### Scenario: Watch patching and rescan leave it alone
- **WHEN** entries are added and removed via watch patches, and then a `Rescan` reassigns every `EntryId`
- **THEN** the parent entry is still present at view index 0 and no `EntryId` was allocated for it
