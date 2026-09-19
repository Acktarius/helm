# 0115. Reconnect before live remote listing, not before tab restore

- **Status**: Accepted
- **Date**: 2026-09-19
- **Area**: helm-core / session restore / connection attempts / remote recovery
- **Related**: openspec/changes/workspace-network-recovery/,
  ADR-0091, ADR-0112, ADR-0114, ADR-0040, ADR-0053

## Context

ADR-0091 staged startup as: build the workspace, run every enabled saved-SFTP
auto-reconnect, and only then apply the session snapshot. That ordering
stopped a remote tab from falling through to a same-shaped local directory
before its provider existed, but it also made local and catalogue tabs wait
on remote attempts. Workspace-network-recovery keeps the collision guard and
narrows the promise: reconnect still precedes a **live** remote listing, not
every tab restore. ADR-0112 already owns typed pane routes and session.toml
v2, including a remote File descriptor; Unavailable is that descriptor in a
failed-open state, not a second route model.

## Decision

Restore local and catalogue tabs so they become usable without waiting for
remotes; schedule opted-in reconnects through the existing bounded attempt
coordinator (ADR-0114) and publish a live remote listing only after that
provider is ready (reconnect-before-live-listing, not
reconnect-before-any-tab-restore). A known remote that cannot open restores
as Unavailable, retaining endpoint and relative path — not a safe local
root, and never a same-path local directory. Local invalid paths and
corrupt stores keep the existing safe fallback. Reconnect and restore
failures remain best-effort, bounded, and secret-free: they must not
prevent the workspace from opening, and callers receive a deterministic
report naming the saved connection or path and its reason without passwords
or keychain values.

## Alternatives considered

- **Keep ADR-0091's wait-for-reconnect-then-restore** — rejected because a
  slow or held remote blocks local work that does not need that provider.
- **Keep safe-root fallback for known remotes** — rejected because it loses
  destination intent and can present unrelated local files at the same VPath.
- **A second startup retry loop** — rejected; recovery consumes the existing
  attempt coordinator rather than inventing one.
- **A second ADR for "Unavailable is a route"** — rejected; ADR-0112 already
  owns typed routes and the persisted remote File descriptor. This ADR only
  amends startup ordering and the recorded remote fallback.

## Consequences

### Positive

- Local browsing and catalogue tabs are usable while remotes are still
  connecting.
- Known remote tabs that cannot open keep their destination instead of
  silently becoming Home or a local collision.
- CLI and desktop still explain reconnect and restore failures without
  exposing credentials.

### Negative

- A remote tab whose reconnect will succeed may first appear Unavailable
  until the matching attempt completes and reopens it.
- The synchronous restore report may not yet contain in-flight reconnect
  outcomes; settled facts remain readable afterward through the existing
  poll/snapshot path.

### Neutral

- Session and connection TOML schemas do not change; Unavailable reuses the
  ADR-0112 remote File descriptor.
- ADR-0091's reserved `/remote/sftp` namespace, secret-free diagnostics, and
  reuse of the core connection path remain in force.
- Ordinary local and OS-mounted tab restore keeps the ADR-0053/0054
  behavior, including safe-root fallback for invalid local paths and corrupt
  stores.

## References

- Change (not yet archived): `openspec/changes/workspace-network-recovery/`
- Design: `openspec/changes/workspace-network-recovery/design.md` (decision 2)
- Supersedes: ADR-0091 (`docs/adr/0091-reconnect-before-remote-session-restore.md`)
- Typed routes: ADR-0112; attempt coordinator: ADR-0114
- Specs: `openspec/changes/workspace-network-recovery/specs/workspace-session/spec.md`,
  `openspec/changes/workspace-network-recovery/specs/connection-manager/spec.md`,
  `openspec/changes/workspace-network-recovery/specs/remote-recovery/spec.md`
