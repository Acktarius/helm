# 0112. Pane identity is a typed route; session.toml version 2 persists it

- **Status**: Accepted
- **Date**: 2026-09-13
- **Area**: helm-core workspace / session store / frontend API / desktop / CLI
- **Related**: openspec/changes/archive/2026-09-13-workspace-network-browser/,
  ADR-0053, ADR-0054, ADR-0085, ADR-0086, ADR-0095

## Context

Helm tabs always owned a filesystem listing. Network exploration lived inside
the Locations menu, so servers, shares, saved shortcuts and mounts looked like
duplicates of file rows. Persisting a Network view as a path would invent a
fake directory, trigger LocalProvider, or drop the tab on restart. Session
restore (ADR-0053, ADR-0054) only knew v1 path strings.

Users need a compact jump list for known places and a normal pane for browsing
servers, without stuffing discovery into the chooser or lying about what a tab
is.

## Decision

A tab owns a **typed route**: File, Network catalogue, or SMB Server. Only a
live File route owns a `ListingSession`, cursor and selection. Catalogue routes
own a stable row cursor and bounded query parameters. History stores typed
routes. File-only commands (`file.copy`, drag, viewer, editor, …) refuse
Network/Server with `NotFileRoute` in core; frontends disable the same ids.

The network catalogue is a **query over facts core already has** (saved
records, mounts, discovery observations). Opening Locations or paging the
catalogue does no network or capacity I/O (ADR-0085). Default window 64, max
256, length 0 is count-only; oversize is a typed error. Share browse and
assisted open run off the workspace lock and reconcile by generation so a late
result cannot replace a tab the user already left.

`session.toml` is **version 2**. Tabs persist the typed route (File keeps VPath
plus trustworthy remote identity when known; history is a typed-route list).
First conversion from v1 validates the whole snapshot, writes
`session.toml.v1.bak`, then atomically replaces the store. Unknown versions and
unknown route kinds fail typed. No secrets enter session state. Downgrade is
restore-the-backup, not a silent rewrite.

Desktop Locations is a compact This device / Saved / Other connected switcher
with pinned Browse network, Connect and Manage. Network and Server render in
the pane (`CataloguePanel`). Existing Add/Connect overlays stay until the
connections slice.

## Alternatives considered

- **Larger Locations popup** — still interrupts the file pane and nests share
  actions in a menu.
- **Frontend-only route** — CLI and TUI would disagree on command availability;
  P2 forbids that.
- **Fake file entries for Network** — would make copy/delete/history act on
  invented paths and restore through LocalProvider.
- **Bump session fields in v1** — a v1 reader cannot round-trip typed routes;
  pretending otherwise would drop Network tabs or coerce them to local paths.
- **Chosen** — one route model in core, versioned persistence, query-only
  catalogue, off-lock browse with captured tab intent.

## Consequences

### Positive
- CLI, desktop and TUI share one refusal and one restore story.
- Opening the switcher cannot stall on discovery or capacity probes.
- A late SMB mount updates known locations without hijacking a moved tab.
- v1 files remain readable; a failed first conversion leaves the legacy file
  intact.

### Negative
- Every File-tab consumer had to switch to `Tab::file()`. Exhaustive tests
  needed contract adaptations, not relaxed assertions.
- Catalogue restore does not authenticate or enumerate shares; unavailable
  remote File tabs stay the recovery slice (order 8).
- TUI catalogue is a route caption, not a table (order 9).
- N02–N05 goldens stay diagnostic; presentation debt is not a session-store
  defect.

### Neutral
- Goldens N01, N17, N19, N22 are accepted on Linux only. Windows/macOS native
  is not claimed.
- Nickname-keyed saved records and the unified editor remain order 7.

## References

- Archive: openspec/changes/archive/2026-09-13-workspace-network-browser/
- Promoted specs: openspec/specs/network-browser/spec.md,
  openspec/specs/workspace-session/spec.md,
  openspec/specs/session-store/spec.md,
  openspec/specs/network-share-controls/spec.md,
  openspec/specs/frontend-api/spec.md,
  openspec/specs/helm-cli-ls/spec.md,
  openspec/specs/desktop-playwright/spec.md
- Evidence: design/workspace-refresh/evidence/workspace-network-browser/
