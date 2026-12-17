# 0208. Recover incomplete Auto name searches with a folder scan

- **Status**: Accepted. [ADR-0209](0209-default-find-to-auto.md) supersedes the default setting only.
- **Date**: 2026-12-17
- **Area**: Find, workspace and search engine
- **Related**: [ADR-0166](0166-use-os-name-indexers-as-an-optional-find-source.md), [Fast Find workflow](../../openspec/changes/archive/2026-12-17-fast-find-workflow/proposal.md)

## Context

An index can return a large batch of paths before reaching its candidate limit or reporting a failure. Helm filters those paths by depth as it verifies them. A broad query can exhaust the limit on deep descendants before returning a single file at the requested depth. A user may already have selected a verified hit when the failure arrives.

## Decision

In Auto, list a depth-zero root directly. For other eligible roots, retain the index admission rules in ADR-0166. If the index fails or reaches its limit, scan the affected root even when it already produced hits. Preserve the published hits and their identifiers. Apply the same path comparison rules to suppress duplicates during the scan. Show the actual source and reason per root. Cancellation ends the search.

Index only remains strict. It checks depth on the verified candidates and reports incomplete coverage when the index stops early. A user can retry the submitted search against folders. Preserve the existing default and avoid background indexing.

## Alternatives considered

- Returning a partial set in Auto could hide matching shallow files even when direct enumeration is available.
- Restarting the whole search would repeat work for other roots and invalidate the selection.
- Walking every root after a successful index query would erase much of the benefit of indexed lookup.

## Consequences

### Positive

A provider limit or failure no longer silently ends the search for that root in Auto. All frontends get the same behavior.

### Negative

The fallback can take as long as a folder scan plus the initial index query. Deduplication needs temporary storage proportional to the verified hits for that root.

### Neutral

An index that finishes normally can still omit excluded or recently changed files. The explicit folder retry remains useful. As with other ongoing searches, files may change after verification.

## References

- [Find files specification](../../openspec/specs/find-files/spec.md)
- [Desktop Find specification](../../openspec/specs/desktop-find/spec.md)
