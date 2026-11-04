# 0130. Learned folders live in a separate, core-owned, decayed store with privacy guardrails

- **Status**: Accepted
- **Date**: 2026-11-04
- **Area**: helm-core suggestions / settings / folder query / CLI, desktop and TUI frontends
- **Related**: [folder-suggestions archive](../../openspec/changes/archive/2026-11-04-folder-suggestions/), [ADR-0131](0131-a-learned-feature-default-is-bound-to-a-pre-registered-gate.md), [ADR-0126](0126-favorites-store-writes-the-lowest-schema-version-its-contents-need.md)

## Context

8b's folder picker offered favorites and session-only recents, and forgot everything at exit. Durable "folders you use often" suggestions mean Helm keeps a record of where the user goes. That is a privacy surface, and a write on the navigation path. Several Helm processes (desktop, TUI, CLI) can run against the same data at once, and every one of them must show, forget and delete the same records.

## Decision

Learned folders live in their own file, `folder-suggestions.toml`, in the platform data directory. Core owns it, and frontends never read or write it directly. Each record holds only:
- a local folder path (lossless segments);
- an exponentially decayed visit value (half-life 7 days, score floor 0.05);
- a UTC day.

There are no finer timestamps, no visit sequence, no files and no remote routes. At most 500 records are kept; the lowest-ranked record is evicted, including a newcomer that ranks below every retained record.

Only successful visits to eligible folders are learned:
- the listing completed;
- a local route on a cached fixed volume;
- not temp, trash, Helm's data folder, network, removable or an unknown volume (network and removable can be opted in);
- not matched by a user exclusion pattern.

Eligibility is decided from cached data, with no I/O on navigation. Writes are debounced, cross-process locked and checked against the store's incarnation. Forget, Never suggest, Clear and turning suggestions off are real deletions: off deletes the file, its backup and temp siblings, and reports any file that remains. Those removals invalidate visits still in flight, so nothing removed comes back. A damaged or newer file never blocks browsing. Every frontend reaches the store only through typed core commands and queries.

## Alternatives considered

- **A section in `session.toml` or a v3 `hotlist.toml`** — rejected: it couples lifetimes and backups with favorites. Disabling must delete only learned data, and favorites import, export and backups must never carry it.
- **SQLite or a binary format** — rejected: a new dependency with opaque, hard-to-audit content.
- **Pure visit count, pure recency, or zoxide-style global aging** — rejected: stale heavy use dominates forever, recency is the baseline to beat, and coarse buckets need sub-day timestamps.
- **Record everything and filter at display, or `stat` at visit time** — rejected: the sensitive paths would already be on disk, and I/O on navigation breaks P1 on dead mounts.
- **Write-through or unlocked writes** — rejected: lock churn, lost updates and resurrected forgotten folders.
- **Chosen** — a separate, bounded, decayed, core-owned store with eligibility decided at visit time, debounced locked writes and truthful deletion.

## Consequences

### Positive
- The privacy surface is small and auditable: one file, three fields per record, deleted completely when the feature is turned off.
- All frontends behave identically, because the store, ranking, eligibility and removal live in core; `helm-cli suggestions` drives it headless.
- Navigation stays I/O-free. Visit recording costs about 1–2 ms (release, 500 records).

### Negative
- With suggestions on, picker open and search miss 8b's proposed 100/50 ms goals at 1,000 favorites, 500 suggestions and 200 recents (finding F94, accepted debt). Matching over 500 long paths costs about 15–35 ms.
- Cross-process correctness needs incarnation checks, background rechecks and handoff invalidation. Four of the final-review blockers lived in exactly that seam.

### Neutral
- Removable-media classification lives in `helm-platform` drive entries; the macOS classifier has only fixture coverage.
- An opt-in, bounded, local trace (`HELM_SUGGESTIONS_TRACE`) exists for future ranking work. The product only appends to it and never uses its records.

## References

- Archive: [openspec/changes/archive/2026-11-04-folder-suggestions/](../../openspec/changes/archive/2026-11-04-folder-suggestions/) (`design.md` Decisions 1–11, 13 and the amendments)
- Specs: `openspec/specs/folder-suggestions/spec.md`, `folder-navigation`, `frontend-api`, `settings-store`, `platform-drives`
- Evidence: [design/workspace-refresh/evidence/folder-suggestions/README.md](../../design/workspace-refresh/evidence/folder-suggestions/README.md) (privacy review, performance, limits)
