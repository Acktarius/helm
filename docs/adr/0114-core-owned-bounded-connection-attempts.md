# 0114. Core owns a bounded, cancellable connection-attempt lifecycle

- **Status**: Accepted
- **Date**: 2026-09-14
- **Area**: helm-core workspace connections / helm-api / helm-cli / desktop overlays / TUI consumers
- **Related**: openspec/changes/archive/2026-09-14-workspace-network-connections/,
  ADR-0094, ADR-0095, ADR-0112, ADR-0113

## Context

Connecting to a network location spans slow, partly non-cancellable work: provider
connect, host-key verification, human credential entry, an OS mount dialog and
mount reconciliation. The desktop drove this with frontend promise chains and a
global busy flag, so unrelated work froze, two panes could not share or separate
work honestly, a late OS mount could open over a tab the user had left, and
"connected", "opened", "saved" and "stored in keychain" collapsed into one
success/failure. Order 7 needed observable stages, an explicit Stop waiting that
does not lie about the OS dialog, and a headless equivalent that CLI can drive.

## Decision

**Core owns connection attempts** as a bounded, observable lifecycle; frontends
observe and steer it but never sequence it.

- The coordinator owns attempt IDs, endpoint/auth/action context, typed stages
  (validating, verifying host, credentials required, authenticating, waiting for
  OS, locating mount, opening, finished), a caller generation, deadlines,
  subscribers and separate connection / navigation / saved-record / keychain
  outcomes. Stages are typed wire values, never parsed log text.
- Capture intent under the workspace lock, run provider and OS work **outside** it,
  and reconcile short updates under the lock.
- Work is shared only for an exact endpoint/account/auth-context/action match. Each
  subscriber keeps its own tab/route generation, save intent and credential-storage
  consent; sharing transport never shares consent. Closing one prompt detaches only
  that subscriber. Incompatible connect/disconnect for one endpoint serialize, and
  an ambiguous mount requires explicit mount selection rather than an auto-pick.
- Admission is bounded: 32 pending attempts, 32 subscribers per attempt, 128
  retained terminal results, query window default 64 / max 128. Overflow returns a
  typed Busy instead of allocating indefinitely; in-flight attempts are never
  evicted. Platform deadlines stay: share browse 15 s, interactive SMB at most five
  minutes, silent SMB approximately two seconds; waiting for human input holds no
  worker or network lock and ends when the last interested subscriber leaves.
- **Cancellation is not a claim that an OS mount stopped.** Cancel aborts
  cancellable workers; Stop waiting invalidates that caller's navigation interest
  and says OS sign-in may remain open. A late mount is reconciled into the
  catalogue but MUST NOT hijack a moved or closed tab, and it is not reported as a
  false success.
- Legacy synchronous CLI commands await the same coordinator within the existing
  bounds, so no second lifecycle is exposed; a successful connect without valid
  target intent surfaces an explicit Open action.

## Alternatives considered

- **Frontend promise chains plus one global busy flag** — rejected: it freezes
  unrelated work and cannot coordinate multiple panes or callers.
- **Per-caller ad-hoc timeouts and cancellation** — rejected: no shared work, no
  subscriber accounting, and inconsistent truth about what is still running.
- **Parse provider log/error strings into stages** — rejected: presentation would
  depend on message wording; stages must be typed.
- **Treat Cancel/Stop waiting as "the OS mount stopped"** — rejected: the OS
  credential dialog cannot be cancelled by Helm, so that claim would be a lie.
- **Chosen** — one core-owned bounded coordinator with typed stages, explicit
  subscriber interest, separate outcomes and off-lock work.

## Consequences

### Positive
- Slow or late connection work no longer blocks local navigation or listing.
- Stages, Busy, Deadline and cancellation are typed and testable headlessly (CLI
  product loop), not only through the desktop.
- Multiple panes may share one transport while keeping separate consent and save
  intent; a late mount cannot steal a tab.
- Recovery (order 8) can consume the same attempt surface instead of inventing one.

### Negative
- More core-visible machinery: attempt registry, caps, retention and deadline
  bookkeeping that must be tested for bounds rather than measured as performance.
- Cancellation semantics are intentionally partial (abandon observation), so
  documentation and prompts must explain the residual OS dialog.
- Two race windows remain recorded: the ~2 s silent-SMB deadline can report a
  last-moment mount as a Deadline failure (F176), and the editor's inline
  ambiguous-mount step is unreachable because terminal `AmbiguousMount` carries no
  candidates (F180, minor, needs typed candidates on the terminal result).

### Neutral
- TUI consumes attempt changes per event (F178); batching is deferred.
- The store, mount and endpoint identities this coordinator references are
  ADR-0113 and ADR-0112 concerns.

## References

- Archive: openspec/changes/archive/2026-09-14-workspace-network-connections/
- Promoted specs: openspec/specs/connection-attempts/spec.md,
  openspec/specs/assisted-network-mount/spec.md,
  openspec/specs/desktop-connections/spec.md,
  openspec/specs/helm-cli-ls/spec.md, openspec/specs/frontend-api/spec.md
- Evidence: design/workspace-refresh/evidence/workspace-network-connections/
