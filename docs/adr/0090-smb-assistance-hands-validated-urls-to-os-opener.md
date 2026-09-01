# 0090. SMB assistance hands validated URLs to the OS opener

- **Status**: Accepted — **Open success, wait, and quiet remount argv amended by
  ADR-0092**
- **Date**: 2026-08-31
- **Area**: helm-platform / helm-core / frontend API / assisted network mount
- **Related**: openspec/changes/archive/2026-08-31-networking-assisted-mount/, ADR-0038,
  ADR-0039, ADR-0089, ADR-0092

## Context

ADR-0038 keeps SMB authentication, mounting, and mount policy in the operating
system. Helm can discover an unmounted SMB server, but discovery does not reveal
a share and the current `Mount with OS` row is a dead end. Helm needs a useful
handoff without invoking a mount tool, accepting credentials, or claiming that
the handoff mounted anything.

## Decision

Keep mounting OS-owned. `helm-platform` prepares one validated SMB assistance
plan from an explicit host and share: the current OS label, a canonical
`smb://host/share` URL, and exact copyable platform command text. Command text is
display-only and Helm never executes it.

Extend the injected system-opener boundary to accept a validated SMB URL as one
argument to the OS default handler, without shell joining or waiting for mount
completion. Core and CLI callers supply only host and share; the command boundary
rebuilds the plan so an arbitrary caller-provided URL cannot reach the opener.

The handoff never requests, carries, or stores credentials. Interactive Open
still uses the OS URL handler, not a mount executable. Quiet startup remount
via planner argv is ADR-0092. The handoff does not prove authentication
succeeded unless a matching network Location is listed (ADR-0092).
ADR-0038's no in-app SMB provider and OS-owned mount policy remain in force.

## Alternatives considered

- **Invoke `mount`, `gio mount`, or a platform mount API from Helm** — rejected
  because Helm would own privilege, credential, and mount lifecycle policy that
  ADR-0038 assigns to the OS.
- **Accept a complete URL in the open command** — rejected because an arbitrary
  caller-controlled URL could bypass SMB host/share validation.
- **Keep the discovered row informational** — rejected because it leaves users
  with no product path from a discovered server to the OS mount flow.
- **Add an in-app SMB provider** — rejected for this slice; ADR-0038's dependency
  and distribution constraints have not changed.

## Consequences

### Positive

- Desktop and CLI can preview the same URL and command without duplicating
  platform policy.
- The explicit open action gives users an OS-authenticated path from discovery
  while keeping credentials out of Helm.
- Fakes can prove plan and opener behavior without a LAN or desktop session.

### Negative

- Starting the OS handler does not tell Helm whether authentication or mounting
  later succeeded.
- The user must provide a share name because discovery supplies only the server.
- URL planning and opener failures add typed platform error cases.

### Neutral

- Mounted SMB shares still enter Helm only as OS network Locations through the
  existing local VFS path.
- NFS, AFP, WebDAV, FTP, automatic mount-state polling, and unmount remain out of
  scope.

## References

- Change: openspec/changes/archive/2026-08-31-networking-assisted-mount/
- Design: openspec/changes/archive/2026-08-31-networking-assisted-mount/design.md
- Assisted-mount delta: openspec/changes/archive/2026-08-31-networking-assisted-mount/specs/assisted-network-mount/spec.md
- System-open delta: openspec/changes/archive/2026-08-31-networking-assisted-mount/specs/system-open/spec.md
