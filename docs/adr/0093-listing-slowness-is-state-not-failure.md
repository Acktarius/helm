# 0093. Listing slowness is state, not failure

- **Status**: Accepted
- **Date**: 2026-09-04
- **Area**: listing engine / frontend API / file panels
- **Related**: openspec/changes/archive/2026-09-04-network-listing-budgets/,
  ADR-0002, ADR-0032, ADR-0033, ADR-0052

## Context

The listing engine treated 200 ms without a first batch as failure and aborted
an unfinished listing after 30 seconds. That is too short for healthy network
shares and can truncate large listings. OS-mounted GVfs and CIFS shares also use
the local VFS provider, so provider kind alone cannot identify them. A blocked
provider call cannot be freed by ending the receiving loop, which made the old
timeout look stronger than it was.

## Decision

Treat elapsed listing time as observable state, never as failure. Measure the
time since the last landed batch: show `Slow` after 500 ms, then `Stalled` after
1 second for local paths or 5 seconds for network paths. Only a provider error
sets `Failed`; directory listings have no elapsed-time hard abort.

Choose the network budget when the resolved provider is remote or the
longest-prefix cached Location is `Network` or `Remote`. Do not probe the
filesystem while opening a listing.

Expose `Stalled` and `Cancelled` on the wire and provide an addressed
`CancelListing` mutation. Cancellation is terminal but is not an error: it
keeps the current path and every landed row. Frontends offer Retry and Back;
Back uses tab history and safely does nothing when no prior directory exists.

## Alternatives considered

- **Raise the timeout** — rejected because any fixed failure deadline still
  misclassifies a sufficiently slow healthy provider and can discard results.
- **Classify only by provider kind** — rejected because OS-mounted network
  shares deliberately appear as local-provider paths.
- **Probe mount state per navigation** — rejected because cached Locations
  already carry the needed classification without adding open-path I/O.
- **Reuse `Failed` for stalled or cancelled work** — rejected because waiting
  and a user choice are not provider errors.

## Consequences

### Positive

- Healthy slow and empty network directories can finish without false errors.
- Partial rows remain visible through stalls and user cancellation.
- Every frontend can distinguish working, stalled, cancelled, and failed states.

### Negative

- A genuinely wedged provider remains stalled until the user cancels or drops
  the session; this does not forcibly stop a provider call already blocked in
  external code.
- The wire enum and cancel command are coordinated contracts across all
  frontends.

### Neutral

- Find keeps its separate no-progress hard deadline.
- The pre-session provider metadata probe remains outside this decision.
- Cancel has no command-registry entry or key binding.

## References

- Archive: `openspec/changes/archive/2026-09-04-network-listing-budgets/`
- Specs: `openspec/specs/listing-deadlines/spec.md`,
  `openspec/specs/listing-engine/spec.md`,
  `openspec/specs/frontend-api/spec.md`,
  `openspec/specs/file-panel/spec.md`
