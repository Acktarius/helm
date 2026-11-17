# 0140. A watch rescan reconciles the listing in place and keeps surviving ids

- **Status**: Accepted
- **Date**: 2026-11-17
- **Area**: helm-core / listing engine, workspace; helm-vfs / local watcher
- **Related**: [ADR-0011](0011-entryid-stability-scoped-to-one-enumeration.md) (amended), ADR-0014, ADR-0054, [archive](../../openspec/changes/archive/2026-11-17-pane-state-survives-refresh/proposal.md), [UX audit](../reports/ux-audit-2026-11-17.md)

## Context

ADR-0011 accepted that a watch `Rescan` rebuilds the table and reassigns every `EntryId`. Tabs then
cleared their marks and rebound only the cursor by name. That was meant to be rare. In practice
Helm's own copy produced it about once a second: staging files reached the watcher, `metadata`
refused them with `NotFound`, and `NotFound` escalated to a rescan. While files arrived, every mark
in the target pane vanished, Shift+arrow ranges restarted, and a cursor move read before
reconciliation landed on `..`.

## Decision

A `Rescan` reconciles the fresh enumeration into the existing table by raw name. A survivor keeps
its `EntryId` and stamp and takes the fresh metadata. A name whose object changed (object identity
known on both sides and different, or file/directory kind flipped) is treated as removed and gets a
new id. Gone names are removed and new names inserted. The enumeration epoch does not move. A rescan
therefore behaves like a large patch batch: selection, cursor and keyboard ranges survive it for
every entry that still exists, and commands act on what the user chose. Separately, providers do not
report their own staging names to watchers, and a re-stat that answers `NotFound` removes the name
instead of rescanning.

## Alternatives considered

- **Remap old ids to new ids for one epoch step** — rejected: two id spaces live at once, and every
  epoch-comparing consumer (size jobs, transfer captures, find, operation reconciliation) would
  need the map.
- **Only stop the staging-file rescans** — rejected alone: genuine rescans (watch overflow, backend
  errors) would still wipe a user's marks.
- **Chosen** — in-place reconcile; matches Total Commander keeping marks through a re-read.

## Consequences

### Positive

- Marks, cursor and ranges survive a refresh; commands after a refresh act on the chosen files
  instead of being refused as "nothing chosen".
- No full re-read per copied file batch, so less lock contention on the watch path.

### Negative

- The epoch guards from ADR-0011 are now dormant. Twenty-one unit tests reach them through a
  test-only per-thread switch until a follow-up removes the guards and the switch together.
- A same-name replacement on a provider without object identity keeps the old id.

### Neutral

- `Modified` re-stats still remove and re-insert (new id); unchanged by this decision.

## References

- Archive: openspec/changes/archive/2026-11-17-pane-state-survives-refresh/
