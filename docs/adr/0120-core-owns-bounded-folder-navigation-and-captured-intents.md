# 0120. Core owns bounded folder navigation and captured intents

- **Status**: Accepted
- **Date**: 2026-10-07
- **Area**: core navigation / frontend queries / remote coordination
- **Related**: [Favorites archive](../../openspec/changes/archive/2026-10-07-workspace-favorites-navigation/), ADR-0002, ADR-0112, ADR-0113, ADR-0114, ADR-0115, ADR-0119

## Context

A folder picker combines durable favorites, session visits and exact existing
tabs. Frontend filtering of a complete list would duplicate desktop/TUI rules
and break bounded payloads. Resolving paths against whichever pane becomes
active, or finishing a remote connection after a tab changes, can navigate the
wrong destination or disturb selected source files.

## Decision

Own matching, ranking, typed deduplication, recents, path resolution, completion
and activation in core. Frontends consume bounded pages of the complete accepted
collection: 50 default, 200 maximum, with query/revision identity. Ordinary
queries use cached favorites, up to 200 session-only successful visits and live
tab metadata, without provider probes or connection work. Saved order does not
learn from visits; an Open tabs result names its exact switch target. Display
text, including URI-encoded copied remote addresses, is never target identity.

Capture source/opposite pane, tab and route generations once at invocation.
Carry explicit current/new/other/other-new/switch modes through asynchronous
work, revalidating before publication. Other-pane modes retain source focus and
selection; same-folder activation is a no-op. Refuse stale captures and local
validation failures without retargeting or creating a failed empty tab. Coalesce
repeated activation into one intent. Pick-only resolution returns the same typed
destination without navigation, listing, metadata or connection side effects.

Run local completion outside the workspace lock with bounded scan/windows and
eight retained worker permits. Cancellation prevents stale publication but does
not release a permit until blocked I/O exits. Remote activation uses the existing
saved-connection and bounded attempt coordinator only on explicit user intent;
connection acceptance and eventual listing outcome remain separate. Save an
unsaved connection before its favorite, retain partial outcomes and retry against
the same persisted ID. Forgotten references remain explicitly repairable.

## Alternatives considered

- **Frontend-owned filtering/navigation** — duplicates rules and requires full
  listings or divergent behavior; rejected under P1/P2.
- **Display strings or current active pane as identity** — loses native path
  fidelity, deep remote identity or delayed pane intent; rejected.
- **Synchronous remote preflight or a new connection workflow** — blocks browsing
  and duplicates trust/sign-in/cancellation ownership; rejected.
- **Bounded core queries and captured intents** — chosen to make all frontends
  share one headless, testable navigation contract.

## Consequences

### Positive

- Desktop, CLI and terminal presentation can share matching and navigation rules.
- Delayed completion/reconnect cannot overwrite newer routes or source marks.
- Destination forms can reuse pick-only resolution without hidden browsing work.
- Counter/barrier tests and CLI/native destination assertions prove real seams.

### Negative

- Frontends must retain result IDs, generations and separate async outcomes.
- Cancellation cannot stop arbitrary OS/provider I/O; held work remains bounded.
- Recent visits are intentionally lost when the session ends.

### Neutral

- No global index, provider, auth system or live remote completion is introduced.
- Order 9 owns terminal picker/manager presentation; desktop acceptance does not
  certify terminal layout, Linux/macOS native UI or live SMB execution.
- Proposed latency goals are measured with visible variance; existing P1 gates
  remain unchanged.

## References

- [Archived design and deltas](../../openspec/changes/archive/2026-10-07-workspace-favorites-navigation/)
- [Promoted folder-navigation spec](../../openspec/specs/folder-navigation/spec.md)
- [CLI grammar and shared entry points](../running-helm.md)
- [TUI handoff](../../design/workspace-refresh/TUI.md)
- [Identity and store boundary](0119-favorites-use-stable-typed-identity-and-serialized-v2-transactions.md)
