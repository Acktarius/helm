## MODIFIED Requirements

### Requirement: Incremental sort on four keys
The engine SHALL sort by name, extension, size, or mtime, ascending or descending, always dirs-first and by a deterministic total order (equal keys fall back to natural name ascending, then to `EntryId`), with natural case-insensitive name ordering. Under the size key, directories with a computed recursive total (`dir_size_computed`) SHALL be ordered by that total, and directories without one SHALL sort after them in both directions, ordered among themselves by natural name ascending. Their raw provider size MUST NOT influence their order. Re-sorting 100k entries MUST complete within the §3 budget (50 ms on reference hardware).

#### Scenario: Sort key switch
- **WHEN** the sort key changes from name to size descending
- **THEN** the view reorders files by size within the dirs-first partition, and ties resolve by a deterministic total order rather than by the previously displayed order: equal keys fall back to natural name **ascending** (regardless of the requested direction), then to `EntryId`. So the same entries always produce the same view for a given key/direction — but switching to a descending key does not preserve the tie order the previous view happened to show.

#### Scenario: Natural ordering
- **WHEN** a directory contains `file2` and `file10`
- **THEN** name-ascending order yields `file2` before `file10`

#### Scenario: Uncomputed directories sort after computed ones
- **WHEN** a listing holds directories `a` (computed 5 MB), `b` (uncomputed, raw size 4096) and `c` (computed 1 KB), sorted by size
- **THEN** descending order yields `a`, `c`, `b`; ascending order yields `c`, `a`, `b`
