# 0076. Pane capacity is a cached location projection

- **Status**: Accepted
- **Date**: 2026-08-16
- **Area**: core / frontend API / desktop pane chrome
- **Related**: openspec/changes/archive/2026-08-15-show-pane-drive-capacity/, ADR-0017, ADR-0018, ADR-0056, ADR-0075

## Context

Helm already discovers raw drive capacity through the platform Locations path, while pane chrome separately resolves provider identity for the current path. Showing space in every pane creates two risks: duplicating mount matching in a frontend, or turning a routine pane render into storage I/O that can block on a slow network mount. Capacity also has two values that are only meaningful as a pair: total bytes and available bytes.

## Decision

Treat pane capacity as an optional, atomic projection of the same cached typed `Location` that supplies pane provider identity. Core selects one segment-aware longest-prefix location match and copies both raw byte values into `PaneChromeSnapshot`, or omits the object. Answering `Query::PaneChrome` must read only an existing drive-cache snapshot; it must not enumerate mounts, refresh locations, or probe storage.

Keep mount selection, cache policy, and raw values in core. Keep binary formatting, used-space arithmetic, responsive copy, accessibility, and active-pane emphasis in the frontend. A successful explicit Locations load may trigger a bounded pane-chrome reread, but pane rendering itself never starts a drive probe.

## Alternatives considered

- **Match `Query::Locations` in each frontend** — rejected because it duplicates path and mount semantics and creates two asynchronous owners for one pane row.
- **Probe capacity from every pane render or navigation** — rejected because mounted network storage can block the main product path.
- **Expose independent optional total and available fields** — rejected because it permits partial capacity states that every consumer must repair.
- **Put capacity in a bottom status line or append it to breadcrumbs** — rejected because it separates the value from its drive or makes long paths compete with the number.

## Consequences

### Positive

- Provider identity and capacity cannot disagree about which mount serves a pane.
- Pane chrome stays bounded and free of storage I/O.
- Unknown, remote, cold-cache, and failed-probe states remain honest and usable.
- All frontends receive one additive raw-byte contract without inheriting desktop presentation rules.

### Negative

- Capacity can be absent or stale until the explicit Locations lifecycle populates the cache.
- The desktop needs a careful chrome-only refresh path that cannot disturb listing, cursor, filter, or scroll state.

### Neutral

- The fixed-height desktop strip consumes a small amount of vertical space to keep the two pane bodies aligned.
- Future refresh policy changes must update the shared Locations cache rather than bypass this boundary.

## References

- Archive: openspec/changes/archive/2026-08-15-show-pane-drive-capacity/
- Promoted API requirement: openspec/specs/frontend-api/spec.md
- Promoted desktop requirement: openspec/specs/file-panel/spec.md
