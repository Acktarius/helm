# 0133. Dynamic targets resolve only on open or explicit preview

- **Status**: Accepted
- **Date**: 2026-11-07
- **Area**: core / favorites
- **Related**: [favorite-dynamic-targets archive](../../openspec/changes/archive/2026-11-07-favorite-dynamic-targets/), [ADR-0120](0120-core-owns-bounded-folder-navigation-and-captured-intents.md), [ADR-0132](0132-dynamic-favorites-are-explicit-templates.md)

## Context

Date, known-folder and environment tokens need no directory listing. `{newest:…}` needs one bounded child listing, and `{repo}` needs a bounded ancestor walk. Doing that work while the favorites picker is searching or paging would put I/O on the warm path and could change the highlighted target between preview and open.

## Decision

Resolve a dynamic target only when the favorite is opened or explicitly previewed. Opening the picker, searching and paging do not resolve. Date, known-folder and environment tokens do no directory, metadata or network I/O. `{newest:…}` and `{repo}` do bounded local I/O only on that explicit intent, stay cancellable, and do not hold the workspace lock.

The picker shows the resolved path before navigation. `{newest:…}` and `{repo}` show it after Show target. If a displayed preview no longer matches the target resolved on open, Helm reports the change and does not navigate. Failures are typed. A missing folder is created only after confirmation, through the ordinary New folder operation, and only for literal and date segments.

Date-only templates on a saved connection resolve without connecting. Known folders, environment variables, `{newest:…}` and `{repo}` are local only and are rejected on a remote target when saved.

## Alternatives considered

- **Resolve while searching so the detail line is always current** — rejected: search would do I/O, and a preview could go stale before Enter.
- **Navigate first and show the path afterward** — rejected: the user would land somewhere they had not seen, including a folder that changed since preview.

## Consequences

### Positive

Search stays free of resolution I/O. Open uses the path the user was shown, or reports that it changed.

### Negative

`{newest:…}` and `{repo}` show a template until the user asks for the target. A preview is a point in time, not a watch.

### Neutral

Create-missing uses the existing Mkdir queue and Undo. Windows ordinary Undo stays unavailable where the provider already says so.

## References

- [Dynamic folder targets](../../openspec/specs/dynamic-folder-targets/spec.md)
- [Frontend API](../../openspec/specs/frontend-api/spec.md)
