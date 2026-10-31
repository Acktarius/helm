# 0127. Place activations are captured, two-phase and undoable

- **Status**: Accepted
- **Date**: 2026-11-01
- **Area**: core workspace / folder navigation / frontends
- **Related**: [favorite-places archive](../../openspec/changes/archive/2026-11-01-favorite-places/), [ADR-0120](0120-core-owns-bounded-folder-navigation-and-captured-intents.md), ADR-0126

## Context

Favorites can now restore a left/right pair, open a group as tabs and carry a
view preset. Each of these touches several tabs and may start connections. The
behavior must be the same from the CLI, desktop and TUI, must not leave a
half-opened layout, must stay bounded, and must not turn favorites into a hidden
per-folder view policy.

## Decision

Core owns every place activation through the shared folder-open path (ADR-0120).
A pair has fixed `left` and `right` sides that open in those panes whatever pane
invoked it; Open swapped exchanges them for one activation only. The default
opens a new tab per side and reuses a same-pane tab already at the typed target;
current-tabs mode navigates the captured tabs with history.

Pair activation is two-phase: every synchronously knowable check for both sides
(local preflight, target and mount resolution, saved connection, captured tab
generations) completes before any pane changes. A remote side is accepted into
the shared connection and recovery state, gets its tab at acceptance and owns it
until its first listing settles; a later failure affects only that tab. Group
entries are independent: at most 16 tabs per activation (typed refusal unless
truncation is accepted), starts beyond the folder-work permits are queued, and
same-connection entries share one attempt but list their own folders.

A preset belongs to the activation: applied once to the arrival session after
configured defaults, reapplied in place for a reused tab, kept for a remote
retry until a listing succeeds, and dropped by any other navigation, cancellation
or restore. The newest-file landing is a pending cursor resolved in one pass over
the settled view. The latest pair or group activation leaves a session-only
receipt; Undo open reverts each untouched effect independently and is separate
from file-operation Undo. Picker actions use scoped bindings; no global chord.

## Alternatives considered

- **Sides relative to the invoking pane (TC/DC style)** — rejected: one favorite
  would produce mirrored layouts depending on focus.
- **Navigate current tabs by default** — rejected: discards selections, and Undo
  could only go Back.
- **Best-effort pairs / all-or-nothing groups** — rejected: a half-opened pair is
  not the requested place; one stale entry should not block a group.
- **Folder-bound or sticky presets** — rejected: a carried filter would silently
  hide files in later folders.
- **Folding Undo open into Ctrl+Z** — rejected: mixes navigation into job-based
  file Undo.

## Consequences

### Positive

One owner for pair, group and preset semantics across all frontends; missing
local sides change nothing; remote failures keep a recoverable tab; activation
is bounded and reversible.

### Negative

Remote place tabs exist before their listing succeeds and need settlement logic
(cancellation, provider loss, retry) that ordinary navigation does not. An SMB
share not mounted at acceptance shows a display-only stand-in path until it
connects.

### Neutral

`hotlist.go`, `hotlist.open_group` and `hotlist.undo_open` keep the existing
favorite command family; availability is exposed through `Query::PlaceAvailability`.

## References

- [Folder navigation contract](../../openspec/specs/folder-navigation/spec.md)
- [Workspace session contract](../../openspec/specs/workspace-session/spec.md)
- [Command registry contract](../../openspec/specs/command-registry/spec.md)
- [Evidence](../../design/workspace-refresh/evidence/favorite-places/README.md)
