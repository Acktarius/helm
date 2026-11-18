# 0143. Manual refresh keeps cache under a fresh source

- **Status**: Accepted
- **Date**: 2026-11-18
- **Area**: Listing engine / workspace navigation
- **Related**: ADR-0002; ADR-0140; `openspec/changes/archive/2026-11-18-stable-folder-refresh/`

## Context

Windows can enumerate most files before the subfolders in a large directory.
Manual refresh replaced the settled listing with an empty streaming session,
so known folders disappeared until their names arrived again. Reusing the watch
rescan path would retain the old action context, while retaining rows only in
the frontend could present actions the backend no longer recognizes. The
existing refresh rules also invalidate marks, cursor and held source captures.

## Decision

Carry the previous core listing into a fresh manual-refresh session when the
resolved provider instance and provider-relative directory are unchanged. Move
the table after route/local-directory preflight succeeds; do not clone the
entire listing under the workspace lock. A changed provider starts without
cached rows from its predecessor.

Treat this table as known display data under a new source identity. Apply the
same view defaults, context reset and history semantics as ordinary refresh.
Cached numeric entry ids never retain the previous source's action authority;
captured actions must still pass the existing source/context checks.

Read the replacement through the existing cancellable, deadline-aware core
pump. Keep cached rows queryable while accumulating incoming batches, then
reconcile one complete successful snapshot. Failed, incomplete or cancelled
reads do not replace the visible cache with partial data. Release unpublished
replacement buffers when the source is superseded or dropped.

Apply queued watch events after the replacement read settles, so the snapshot
cannot overwrite an already-applied newer event. Keep uncached navigation
streaming and frontend queries bounded. No frontend cache, API shape or
provider enumeration-order guarantee is added.

## Alternatives considered

- **Reuse the existing session's watch rescan**: retains source authority and
  would change explicit refresh's selection and stale-action contracts.
- **Retain rows only in the frontend**: leaves the backend unable to validate
  interaction with those displayed rows during the replacement read.
- **Require directories-first provider enumeration**: cannot provide a general
  early-folder guarantee for existing local, archive and remote providers.
- **Hide all rows until the read finishes**: prevents reordering but makes a
  slow refresh blank even though the previous listing is already known.
- **Chosen**: a fresh source with a moved core cache and one completed
  replacement snapshot.

## Consequences

### Positive

- Known folders remain available during a slow refresh.
- Source identity still fences stale actions even when numeric ids survive.
- Existing cancellation, deadlines and error reporting remain in use.
- Desktop, CLI and TUI consume the same core behavior without new wire fields.

### Negative

- A refresh temporarily holds cached and replacement data in core, as a watch
  rescan already does; frontends continue to hold bounded windows.
- Newly discovered changes publish when the replacement read settles.
- Retaining known rows improves visibility rather than physical read speed.

### Neutral

- Initial navigation into an uncached directory continues to stream.
- Explicit refresh still resets marks/cursor and preserves history stacks.
- No dependency, settings schema or API version changes.

## References

- [Archived change](../../openspec/changes/archive/2026-11-18-stable-folder-refresh/)
- [Verification and native build](../reports/folder-refresh-2026-11-18/README.md)
- [Listing contracts](../../openspec/specs/listing-engine/spec.md)
- [Workspace contracts](../../openspec/specs/workspace-session/spec.md)
