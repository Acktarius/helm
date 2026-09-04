# 0094. Network opens skip synchronous metadata preflight

- **Status**: Accepted
- **Date**: 2026-09-04
- **Area**: workspace navigation / listing engine / network locations
- **Related**: openspec/changes/archive/2026-09-04-network-location-identity/,
  ADR-0032, ADR-0033, ADR-0093

## Context

Workspace navigation used `provider.metadata()` to reject a missing or
non-directory target before replacing the current tab. That preserves useful
fail-before-replace behavior on local storage, but an OS-mounted SMB path uses
the local provider even though its metadata call can block indefinitely. Listing
deadlines cannot help because no `ListingSession` exists until that synchronous
preflight returns.

ADR-0093 made listing slowness observable and classified OS-mounted network
paths from cached Locations. It deliberately left this pre-session metadata
probe outside its decision. That carve-out still allowed a wedged share to
freeze navigation before Slow, Stalled, Cancel, or a provider error could be
shown.

## Decision

Use the existing cached listing-budget classification to choose the navigation
preflight. Local targets keep the synchronous metadata and directory check.
Network and Remote targets skip metadata, replace the tab with a background
`ListingSession`, and let `provider.list()` report success, a typed failure, or
the existing Slow/Stalled states.

Classification remains cache-only. Provider kind identifies direct remote
providers; the deepest cached Location identifies OS-mounted network paths.
Navigation must not probe or refresh Locations to make this choice.

## Alternatives considered

- **Keep metadata preflight for every target** — rejected because one blocked
  network provider call freezes the command before observable listing state
  exists.
- **Put metadata on a thread and wait for a deadline** — rejected because Rust
  cannot stop the provider call; retries against a wedged mount would leave
  blocked threads behind.
- **Remove preflight everywhere** — rejected because fast local checks preserve
  the established non-destructive failure contract at no network cost.
- **Classify only by provider kind** — rejected because GVfs and CIFS mounts are
  served through the local provider.

## Consequences

### Positive

- A dead network share cannot block navigation in a synchronous metadata call.
- Network failures use the same typed, cancellable listing surface as other
  provider failures.
- Local missing and non-directory targets still leave the current tab unchanged.

### Negative

- A bad Network or Remote target can replace the current tab with a failed
  listing; Back is the recovery path.
- A provider call already blocked inside the listing worker still cannot be
  forcibly stopped, matching ADR-0093.

### Neutral

- Listing thresholds and cancellation semantics do not change.
- Location identity, labels, and persisted session formats do not change.

## References

- Archive: `openspec/changes/archive/2026-09-04-network-location-identity/`
- Specs: `openspec/specs/workspace-session/spec.md`,
  `openspec/specs/listing-deadlines/spec.md`
