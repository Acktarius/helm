## Context

SMB assistance today plans a copyable `gio mount` command and hands `smb://host/share` to `xdg-open`. Success means spawn started. The Add network location dialog requires Preview, then “Open in system file manager,” and never changes the pane. Saved connections are SFTP-only (ADR-0040). ADR-0090 forbids Helm executing the mount command.

Users need the dual-pane loop: Open → pane shows the share; remember it; reconnect at startup. Helm still must not speak SMB or store SMB passwords.

## Goals / Non-Goals

**Goals:**

- Open is the only required SMB action; Preview is not a click.
- Opener/GVfs errors appear in the dialog; the false success line is gone.
- A matching OS network Location opens in the pane that invoked the dialog.
- Persist `kind=smb` secret-free connections and reconnect flagged ones at startup.
- Keep P2: CLI save/connect/`smb-assist --open` prove the same domain effects.

**Non-Goals:**

- In-app SMB provider, libsmbclient, Helm-owned SMB passwords.
- NFS/AFP/WebDAV as saved kinds.
- Redesigning the connection-manager chrome beyond listing and connecting SMB rows.
- Changing local `file.open_system` detach behavior.

## Decisions

### Bounded wait only on SMB URL / mount invoke

`file.open_system` stays fire-and-forget. `SystemOpener` gains SMB-specific methods that pipe stderr, wait up to ~2s, and map non-zero exit or captured error text to a typed `OpenerError`. If the child is still running at the budget, detach it on a reaper thread so `Child` drop does not block the command queue. `FakeOpener` records/refuses/fails URLs with a configured reason and never waits.

### Two invoke modes, one planner

The planner already owns the URL and display command. Add structured argv next to that display string (not parsed from it):

- **Handler** (interactive Open / `connections.connect` while the user is present): platform URL opener with the canonical URL (`xdg-open` / `open` / `explorer`).
- **Mount argv** (startup auto-reconnect): Linux `gio mount <url>`; macOS `open <url>`; Windows `explorer.exe` with the UNC. No shell, no credentials.

Helm still does not claim it mounted anything. Success is “a matching network Location is listed and, when a pane is given, opened.”

### Open sequence in core

`locations.open_smb_assist` takes host, share, and optional pane:

1. Rebuild the plan from host/share only.
2. If a network Location already correlates to that host/share, open it in the pane (if provided) and return. Do not spawn.
3. Else invoke Handler with the bounded wait.
4. Refresh OS drives / Locations.
5. If a matching Location exists, open the pane and return.
6. Else if the opener reported an error, return that typed error.
7. Else return a typed “share did not appear” error (dialog stays open).

Correlation reuses the existing host-in-label-or-root match used for discovered SMB.

### Saved SMB is a kind, not a second store

`ConnectionKind::Smb`. TOML:

```toml
[[connection]]
nickname = "media"
kind = "smb"
host = "atheneum"
share = "multimedia"
auto_reconnect = true
```

SFTP entries keep port/username/remote_root. SMB entries MUST have share and MUST NOT require username/port; serializers omit unused SFTP fields. Unknown kinds still fail loud. API `ConnectionInfo` adds optional `share`; SMB rows use empty username, port `0`, `credential_present = false`. `connections.save` accepts `kind` and optional `share`.

`connections.connect` on SMB runs the Open sequence (Handler) against the saved host/share and the caller’s pane when the desktop supplies one. CLI connect uses the workspace active pane.

`run_auto_reconnect` for SMB uses Mount argv, does not navigate a pane, and records nickname success/failure in the existing report.

### Dialog

SMB fields: nickname, host, share, Connect at startup, Open, Close. Copy command stays as a secondary control once a plan exists (auto-query when host+share are valid; no Preview button). Nickname empty → Open without saving. Nickname present → `connections.save` then Open. SFTP save path is unchanged.

### Tests without a LAN

`FakeOpener` plus an injectable drive probe: a network `DriveEntry` whose label/root contains the host is enough to prove pane navigation. A configured URL failure with no matching drive proves the dialog/CLI error path. Startup remount is proven by FakeOpener recording a mount-argv invoke, not a live GVfs.

## Risks / Trade-offs

- [2s budget misses a slow OS auth dialog] → keep the dialog open with “share did not appear”; user authenticates then Open again. Do not lie that the file manager opened.
- [gio mount at startup pops a GUI prompt] → failures go to the existing secret-free startup report; workspace still opens.
- [Existing connections.toml has only sftp] → additive parse; old files load unchanged.
- [ConnectionInfo shape grows] → snapshot-guarded; desktop types regenerate in the same change.
- [Corrrelating host to the wrong mount] → same heuristic as discovery; share name in the path is preferred when present.

## Migration Plan

No data migration. Operators add SMB rows through the dialog or `helm-cli connections save --kind smb`. Rollback is revert: unknown `kind=smb` would fail load, so do not ship smb rows to older binaries.

## Open Questions

None. ADR amendment is recorded at archive time.
