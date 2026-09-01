# 0092. SMB Open waits for a Location; saved SMB remounts via planner argv

- **Status**: Accepted
- **Date**: 2026-09-01
- **Area**: helm-platform / helm-core / helm-cli / desktop / connection-manager
- **Related**: openspec/changes/archive/2026-09-01-networking-smb-open-save-reconnect/,
  ADR-0038, ADR-0040, ADR-0090

## Context

ADR-0090 handed a validated `smb://` URL to the OS default handler and treated
handler start as success. That produced a false “System file manager opened”
when GVfs failed and the pane never moved. ADR-0040 persisted only `kind=sftp`
and left SMB saved kinds out of scope. Users still needed Open to mean the
active pane, typed failure when the share did not appear, and connect-at-startup
without Helm becoming an SMB client.

## Decision

Keep ADR-0038: Helm is not an SMB client. Credentials and mount policy stay
with the OS. Helm still rebuilds the URL from host and share; arbitrary URLs
do not reach the opener.

Revise the handoff:

- **Interactive Open / connect** uses the system URL handler (`xdg-open` /
  `open` / `explorer`) with a bounded wait and captured stderr. Success is a
  matching OS **network Location** opened in the caller pane when provided.
  Already-listed matches MUST NOT spawn. Opener error or a missing Location is
  a typed failure; the pane stays put. Helm MUST NOT claim it mounted the share
  or that a file manager opened.
- **Startup auto-reconnect** for saved `kind=smb` with `auto_reconnect = true`
  spawns the planner’s structured mount argv (Linux: `gio mount <url>`), waits
  the same bound, and does not open a pane. This is the one allowed exception
  to ADR-0090’s “never execute the copyable command.”
- **Saved kind `smb`** is first-class in `connections.toml`: nickname, host,
  share, `auto_reconnect`. No SMB password in Helm, the API, or the keychain
  path used for SFTP.

Local `file.open_system` stays detached.

## Alternatives considered

- **Keep handler-start as success** — rejected: it is a false success when
  GVfs errors and the pane does not move.
- **Use `gio mount` for interactive Open** — rejected: interactive auth belongs
  in the OS URL handler; argv remount is for quiet startup.
- **Store an SMB password in Helm** — rejected: ADR-0038 / ADR-0037; the OS
  owns SMB credentials.
- **In-app SMB provider** — rejected; ADR-0038 unchanged.

## Consequences

### Positive

- Open means the pane, or an honest error.
- Saved SMB places reconnect at startup without a Helm password prompt.
- CLI, desktop dialog, and connection manager share one planner and one Open
  sequence for `locations.open_smb_assist`.

### Negative

- `gio mount` on an already-mounted share can exit non-zero; saved-connect /
  auto-reconnect still fail-closed on opener error before matching a Location
  (leftover vs `locations.open_smb_assist`).
- `connections.connect` still has no pane argument.

### Neutral

- Preview remains a headless CLI default (`smb-assist` without `--open`).
- NFS, AFP, WebDAV, and unmount remain out of scope.

## References

- Change: `openspec/changes/archive/2026-09-01-networking-smb-open-save-reconnect/`
- Specs: `openspec/specs/assisted-network-mount/spec.md`,
  `openspec/specs/system-open/spec.md`,
  `openspec/specs/connection-manager/spec.md`
- Prior: ADR-0038, ADR-0040, ADR-0090
