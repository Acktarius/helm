# 0155. Ephemeral archive inspection in Find with on-demand mount

- **Status**: Accepted
- **Date**: 2026-12-01
- **Area**: `helm-vfs`, `helm-core` (Find), `helm-api`, frontends
- **Related**: `openspec/changes/archive/2026-12-01-archive-content-search/`, ADR-0028, ADR-0041, ADR-0118

## Context

`FindSession` (ADR-0041) walks filesystems on a background worker and streams bounded matches, while archive navigation (ADR-0028) auto-mounts entered archives as path-keyed VFS providers on the workspace `MountTable`. Adding opt-in "Search archives" (`search_archives = true`) across potentially thousands of `.zip`, `.tar`, `.tar.gz`/`.tgz`, `.7z`, and feature-gated `.rar` files creates two hazards if implemented via `MountTable`: mutating workspace mounts from a background find walk would bloat the mount table and leak file handles/memory for every archive touched, while unbounded decompression would expose Find to zip bombs, deeply nested archives, or uncancelable scans.

## Decision

Archive inspection during `FindSession` SHALL be ephemeral, bounded, and strictly opt-in (`search_archives = false` by default, with zero archive sniffs or reads when disabled). `helm-vfs::archive::inspect` streams archive entries and member content directly through a bounded, chunk-cancellable visitor without mutating `MountTable`, enforcing hard safety caps (`FIND_ARCHIVE_DEPTH_DEFAULT = 2`, `FIND_ARCHIVE_DEPTH_MAX = 8`, `16 MiB` per-member content scan cap, `128 MiB` uncompressed budget per archive, and a `100×` expansion-ratio guard past `1 MiB` evaluated per-member for zip and archive/stream-wide for tar/7z). Encrypted, corrupt, or limit-truncated archives are skipped cleanly without panicking, counted in `FindCoverage`, typed in `FindSkipReason`, and force `coverage.complete = false`. Mounting an archive chain on `MountTable` happens only on demand when the user acts on a hit: `find.jump` mounts with rollback on navigation failure; `Query::FindPreview` mounts temporarily and rolls back unconditionally; and active `FindResults` operations (`view.open`, quick view, `file.copy`, `file.move`, `file.pack`) mount only the targeted archive chain(s).

## Alternatives considered

- **Auto-mount every archive during the walk via `MountTable`** — rejected because a search over thousands of archives would retain mounts and handles in workspace state, race with pane navigation, and violate P1 bounded-memory guarantees.
- **Full-archive extraction to temporary directories** — rejected because it writes uncontrolled disk state, defeats streaming cancellation, and amplifies zip-bomb risk.
- **Chosen** — ephemeral bounded inspection in `helm-vfs` paired with on-demand archive-chain mounting in `helm-core::workspace`.

## Consequences

### Positive

- Searching trees with many archives leaves `MountTable` clean and memory bounded.
- Default searches (`search_archives = false`) pay zero archive-inspection I/O.
- Encrypted, corrupt, and bomb-like archives surface truthfully in `FindCoverage` and `FindSkippedPage` across CLI, Desktop, and TUI.

### Negative

- Opening or copying an archive hit incurs a one-time on-demand mount of its enclosing archive chain (and preview unmounts again afterward).
- Solid/random-access archive formats (`.zip`, `.7z`) still require seekable access (local `File::open` or bounded spooling up to the archive cap).

### Neutral

- Extends `FindCriteria`, `FindCoverage`, `FindQueryInfo`, `FindCriteriaDraft`, and `FindSkipReason` additively with serde defaults so existing wire consumers remain compatible.

## References

- Archive: `openspec/changes/archive/2026-12-01-archive-content-search/`
- Related ADRs: ADR-0028 (archive auto-mount), ADR-0041 (FindSession), ADR-0118 (reusable Find criteria)
