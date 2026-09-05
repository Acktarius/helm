# 0092. SMB Open waits for a Location; saved SMB remounts via planner argv

- **Status**: Accepted
- **Date**: 2026-09-01
- **Amended**: 2026-09-01 (interactive Open uses mount argv, not `xdg-open`)
- **Amended**: 2026-09-01 (Linux desktop Open is GIO + GTK `MountOperation`; CLI `--open` inherits stdio; auto-reconnect is a silent short spawn)
- **Amended**: 2026-09-01 (Linux GVfs `smb-share:` Locations; “already mounted” is success)
- **Amended**: 2026-09-05 (selected-share identity and disconnect refined by ADR-0095)
- **Area**: helm-platform / helm-core / helm-cli / desktop / connection-manager
- **Related**: openspec/changes/archive/2026-09-01-networking-smb-open-save-reconnect/,
  openspec/changes/archive/2026-09-01-smb-open-uses-os-mount/,
  openspec/changes/archive/2026-09-04-smb-open-gui-mount/,
  ADR-0038, ADR-0040, ADR-0090, ADR-0095

## Context

ADR-0090 handed a validated `smb://` URL to the OS default handler and treated
handler start as success. That produced a false “System file manager opened”
when GVfs failed and the pane never moved. The first revision of this ADR used
`xdg-open` for interactive Open and `gio mount` only at startup. On Cinnamon /
Nemo, `xdg-open smb://…` fails with GVfs “not mounted” and never shows the OS
credential dialog; `gio mount <url>` does.

## Decision

Keep ADR-0038: Helm is not an SMB client. Credentials and mount policy stay
with the OS. Helm still rebuilds the URL from host and share; arbitrary URLs
do not reach the opener.

Revise the handoff:

- **Interactive Open / connect (Linux desktop)** mounts via GIO
  `mount_enclosing_volume` with GTK `MountOperation` (five-minute bound). That
  is the OS login dialog. Helm does not spawn `gio mount` as the way to show
  it, and never reads the password.
- **Interactive Open (CLI / TTY)** spawns the planner’s structured mount argv
  (Linux: `gio mount <url>`; macOS `open`; Windows `explorer` UNC) with
  **inherited stdio** so a terminal can prompt, and waits until the child
  exits or five minutes, then detaches.
- Success is a matching OS **network Location** opened in the caller pane when
  provided. Already-listed matches MUST NOT spawn. A matching Location after
  invoke wins even if the child exited non-zero. On Linux, GVfs FUSE
  `smb-share:server=…,share=…` directories are those network Locations;
  `gio`/`GIO` “already mounted” is treated as opener success, not a typed
  failure. Opener error with no Location,
  or a missing Location after a successful child, is a typed failure; the pane
  stays put. Helm MUST NOT claim it mounted the share or that a file manager
  opened.
- **Startup auto-reconnect** for saved `kind=smb` with `auto_reconnect = true`
  uses a silent short (~2s) spawn of the planner argv (stdin/stdout discarded,
  no GTK dialog) and does not open a pane, so workspace open is not blocked on
  a password dialog.
- **Saved kind `smb`** is first-class in `connections.toml`: nickname, host,
  share, `auto_reconnect`. No SMB password in Helm, the API, or the keychain
  path used for SFTP.

This is the allowed exception to ADR-0090’s original “never execute the
copyable command”: Helm may spawn the planner argv, never a shell-joined
string, and never with credentials.

Local `file.open_system` stays detached.

## Alternatives considered

- **Keep handler-start as success** — rejected: it is a false success when
  GVfs errors and the pane does not move.
- **Keep `xdg-open` for interactive Open** — rejected after shipping: GVfs
  fails with “not mounted” and never shows Authentication Required.
- **Store an SMB password in Helm** — rejected: ADR-0038 / ADR-0037; the OS
  owns SMB credentials.
- **In-app SMB provider** — rejected; ADR-0038 unchanged.

## Consequences

### Positive

- Open means the pane, or an honest error. Linux desktop users see the OS
  (GVfs/GTK) login dialog; CLI `--open` can prompt on a TTY.
- Saved SMB places reconnect at startup without a Helm password prompt.
- CLI, desktop dialog, and connection manager share one planner and one Open
  sequence for `locations.open_smb_assist`.

### Negative

- Interactive Open blocks the dialog until the OS mount finishes or five
  minutes pass.
- `connections.connect` still has no pane argument (CLI opens the active pane).

### Neutral

- Preview remains a headless CLI default (`smb-assist` without `--open`).
- NFS, AFP, and WebDAV remain out of scope. SMB selected-share disconnect is
  defined by ADR-0095.

## References

- Change: `openspec/changes/archive/2026-09-01-networking-smb-open-save-reconnect/`
- Follow-up: `openspec/changes/archive/2026-09-01-smb-open-uses-os-mount/`
- GUI mount follow-up: `openspec/changes/archive/2026-09-04-smb-open-gui-mount/`
- Specs: `openspec/specs/assisted-network-mount/spec.md`,
  `openspec/specs/system-open/spec.md`,
  `openspec/specs/connection-manager/spec.md`
- Prior: ADR-0038, ADR-0040, ADR-0090
