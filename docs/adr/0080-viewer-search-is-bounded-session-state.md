# ADR-0080: Viewer search is bounded session state

Date: 2026-08-24

## Status

Accepted

## Context

F3 and Ctrl+Q share `ViewerSession`, whose existing contract streams bounded
windows from local or remote VFS providers. Text search must find content
outside the visible window without loading the full file, blocking the
serialized command gateway, or letting results from an old Quick View target
land in a replacement session. Both the headless CLI and desktop must observe
the same search truth.

## Decision

Each active `ViewerSession` owns one cancellable, generation-scoped background
search. The worker reads fixed-size chunks with bounded overlap, keeps at most
one candidate match, and publishes criteria, progress, settled state, and one
active match through the existing bounded `ViewResult`. Next and previous may
cross the file boundary at most once; they never build a whole-file hit list.

Search, next, previous, clear, and one-based goto are typed commands with an
explicit `view` or `quick-view` target. Goto publishes a session-local monotonic
navigation revision only after the bounded line index proves the target exists.
Frontends consume each revision once, reset that consumption only when the
underlying session is replaced, and poll only while search reports `searching`.

Matching is literal text. Default matching folds ASCII case only; Match case
compares UTF-8 bytes exactly. Highlight spans are returned only for lines in the
current window. F3 and Quick View keep separate persisted Wrap preferences.

## Alternatives considered

- **Scan synchronously in the command handler** — rejected because a slow or
  remote file would block unrelated commands at the shared gateway.
- **Search in each frontend** — rejected because unloaded content is invisible
  and behavior would diverge between desktop, CLI, and future frontends.
- **Index and retain every match** — rejected because repeated-content files
  make memory grow with file contents rather than the viewer window budget.
- **Use a separate search-result query** — rejected because its payload could
  race the view window and describe a different session generation.

## Consequences

- Large and remote files stay within the viewer's bounded-memory rule, and
  searches can be cancelled when mode, path, or criteria change.
- CLI and desktop share one core implementation and one typed state contract.
- Previous search may still read most of a file, and the desktop issues bounded
  polling queries until the worker settles.
- Case-insensitive matching is intentionally ASCII-only; Unicode case folding,
  regex, multiline search, replacement, and TUI presentation remain separate
  decisions.
- Navigation revisions are meaningful only inside one viewer session. A
  frontend must preserve consumed revisions across ordinary refreshes but reset
  them when Quick View replaces the session, even when the path is unchanged.

## References

- Archive: `openspec/changes/archive/2026-08-24-viewer-search-and-navigation/`
- ADR-0042: Streaming ViewerSession; no full-file load; re-open/skip; VFS-generic
- ADR-0043: Quick view is a second ViewerSession overlay; listings preserved
