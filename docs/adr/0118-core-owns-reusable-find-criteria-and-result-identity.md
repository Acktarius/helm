# 0118. Core owns reusable Find criteria and result identity

- **Status**: Accepted
- **Date**: 2026-09-30
- **Area**: helm-core / helm-api / CLI / desktop / TUI
- **Related**: [Find archive](../../openspec/changes/archive/2026-09-30-workspace-find-redesign/), [ADR-0041](0041-find-session-virtual-listing.md), [ADR-0113](0113-saved-connection-records-use-stable-ids.md), [ADR-0117](0117-find-dismissal-and-tab-overlay-exit-are-separate.md)

## Context

Expanded criteria, reusable searches and sorted or filtered results must behave
the same through CLI, desktop and TUI. A frontend draft cannot describe an already
submitted search, and an index in a refined page cannot safely identify a hit
after sorting, incoming results or session replacement. Search history can also
retain sensitive text unless its recording policy is explicit.

## Decision

Own typed criteria, submission resolution and result refinement in core.
Resolve current, selected or both-pane roots and relative dates once when a
search starts; retain submitted metadata separately from drafts. Bound roots to
16 and use exact native provider-qualified identities for targeting and lifecycle
checks. Deduplicate overlapping walks and prune explicit exclusions before listing.
Keep missing metadata, unsupported or unreadable content and scan limits visible
as incomplete coverage; negative content matches require a successful full read.

Persist criteria, never results, in versioned `saved-searches.json` under the
documented configuration root. Bound explicit saves to 100 entries and names to
120 UTF-8 bytes; atomic writes preserve prior data and unknown schemas are never
overwritten. Keep recent criteria bounded to 10 with opt-in recording and
clear/disable controls. Loading only returns a draft. Remote roots use stable
saved connection identities and contain no credentials.

Refine and deterministically sort the complete collected hit set in core without
another walk. Serve bounded windows with filtered and collected counts; address
jump and preview by stable hit and session identities. Keep preview reads lazy
and bounded, reject expired ownership, and preserve documented legacy index
semantics. Show in pane feeds all collected matches rather than a filtered page.

## Alternatives considered

- **Frontend criteria and page-local filtering** — rejected because clients
  would disagree and hits outside the loaded page would disappear from refinement.
- **Persist result rows or auto-run loaded criteria** — rejected because results
  become stale and loading would unexpectedly replace the active search.
- **Retain row indexes as refined hit identity** — rejected because sorting and
  replacement can make the same index name a different entry.
- **Record recent searches by default** — rejected because criteria may contain
  content text; explicit saves and opt-in history have different user intent.

## Consequences

### Positive

Headless product loops prove the behavior shared by every frontend. Bounded
observations and stable identity keep large results and asynchronous actions safe.

### Negative

Core owns additional typed validation, persistence and refinement state. Clients
must track both draft and submitted criteria and handle stale-session refusals.

### Neutral

The live VFS walk and single shared session remain; no global index or new search
provider is introduced. Existing workspace-session persistence is unchanged.

## References

- [Archived design](../../openspec/changes/archive/2026-09-30-workspace-find-redesign/design.md)
- [Find contract](../../openspec/specs/find-files/spec.md)
- [Shared API contract](../../openspec/specs/frontend-api/spec.md)
- [Review and product-loop receipts](../../design/workspace-refresh/evidence/workspace-find-redesign/review/README.md)
