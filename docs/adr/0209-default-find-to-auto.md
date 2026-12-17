# 0209. Default Find to Auto for eligible name searches

- **Status**: Accepted
- **Date**: 2026-12-17
- **Area**: Find, settings, desktop, TUI and CLI
- **Related**: [Find controls and results](../../openspec/changes/archive/2026-12-17-find-split-polish/proposal.md), [ADR-0166](0166-use-os-name-indexers-as-an-optional-find-source.md), [ADR-0208](0208-recover-incomplete-auto-name-searches.md)

## Context

A recursive name search across a drive can spend most of its time visiting
directories. Helm already knows how to query an available name index and check
the candidates against the filesystem. Previously, a user had to discover
that option before the first large search could benefit.

## Decision

Use `auto` when `find.use_system_index` is absent or reset. This supersedes
only the default specified in ADR-0166 and retained in ADR-0208. Explicit
`off` remains a preference, even in settings files written by older versions.
Per-search overrides still take precedence. Index only stays a per-search
choice.

Core resolves the method for each submitted search. Desktop and TUI show
the same default as the CLI. Desktop waits for the stored preference before
probing on behalf of the default choice.

Keep the existing per-root coverage and candidate checks. Auto scans folders
for content searches, depth zero, unsupported roots, and unavailable indexes.
It also recovers from interrupted or limited index queries as described in
ADR-0208. A successful index query can still miss a new or excluded file.
Show the source and keep the option to repeat the search against folders.

## Alternatives considered

- Keeping folder scans as the default makes the first search predictable but
  leaves the cost of traversing a whole drive in place.
- Changing only the desktop default makes the same query behave differently
  across clients.
- Maintaining a Helm index adds background work, disk use and a second set
  of rules for freshness and privacy.

## Consequences

### Positive

Eligible name searches can use an existing index immediately. The change
requires no new service and no settings migration.

### Negative

The first search may consult a local index provider. A stale or incomplete
index can return fewer matches than a folder scan even after every returned
candidate has been verified.

### Neutral

Search history remains opt-in. Stored choices and previously submitted
queries keep their meaning. The change introduces no background indexing.

## References

- [Settings store](../../openspec/specs/settings-store/spec.md)
- [Find files](../../openspec/specs/find-files/spec.md)
- [Desktop Find](../../openspec/specs/desktop-find/spec.md)
