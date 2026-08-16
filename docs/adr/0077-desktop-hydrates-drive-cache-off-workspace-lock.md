# 0077. Desktop hydrates the drive cache off the workspace lock

- **Status**: Accepted
- **Date**: 2026-08-16
- **Area**: platform drive cache / desktop startup / pane chrome
- **Related**: openspec/changes/archive/2026-08-16-hydrate-pane-capacity-on-start/, ADR-0032, ADR-0056, ADR-0076

## Context

ADR-0076 keeps pane chrome free of storage I/O by projecting capacity only from an existing drive-cache snapshot. On a cold desktop launch that snapshot is empty, so both panes previously showed unavailable space until the user opened Locations. Starting `Query::Locations` during ordinary startup would fix the display but hold the workspace lock across native probing, which can block on slow mounts.

## Decision

Hydrate the shared drive cache once after the desktop mounts, through a desktop-shell command that clones the cache under a short workspace lock and performs the native read on a blocking worker after releasing that lock. Separate probe serialization from snapshot locking: concurrent first reads share one native probe, while cache-only readers remain immediate during that probe.

Keep this as desktop startup policy rather than a new transport-neutral query. While hydration is pending, the desktop shows `Checking space…`; after it settles, both panes use the existing chrome-only reread and show known capacity or `Space unavailable`. Capacity refresh work must never replace listing rows, cursor, filter draft, held window, or newer pane chrome.

## Alternatives considered

- **Call `Query::Locations` during startup** — rejected because it holds the workspace lock while native mounts are probed.
- **Let each pane start its own probe** — rejected because pane rendering must stay free of storage I/O and duplicate probes would race.
- **Poll capacity or add a new API event** — rejected because one cold-start hydration is enough and the shared cache plus existing pane-chrome query already owns the data path.
- **Keep the manual Locations warm-up** — rejected because the pane display is wrong until the user discovers and performs an unrelated action.

## Consequences

### Positive

- Cold launches move from pending to correct capacity automatically.
- Slow native mounts cannot block unrelated workspace queries or cache-only pane chrome.
- Startup and explicit Locations reads share one probe and one published snapshot.
- The frontend reuses the existing chrome-only merge and preserves panel state.

### Negative

- A permanently blocked native probe leaves the strip at `Checking space…` for the session.
- The drive cache now has separate probe and snapshot synchronization that must remain covered by concurrency tests.

### Neutral

- Capacity is still a cached snapshot rather than a live monitor; no periodic refresh is introduced.
- The desktop owns pending presentation, while core and the API continue to expose only known or absent capacity data.

## References

- Archive: openspec/changes/archive/2026-08-16-hydrate-pane-capacity-on-start/
- Promoted drive-cache requirement: openspec/specs/platform-drives/spec.md
- Promoted pane-startup requirement: openspec/specs/file-panel/spec.md
