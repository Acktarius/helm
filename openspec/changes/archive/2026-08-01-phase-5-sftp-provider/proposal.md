## Why

Phase 5 Tier 1 can open OS network mounts, but Helm still has no first-class remote
VFS. SFTP is the Tier 2 differentiator: browse a remote host in a pane beside local
disks through the same listing path — without a bolted-on FTP mode.

## What Changes

- Add an **SFTP `VfsProvider`** (`russh` / `russh-sftp`) with list/metadata/read;
  write/delete/rename/watch report Unsupported (`watch: false`).
- Extend **Locations** with remote/SFTP roots (connect + open); mount into the shared
  `MountTable`.
- **CLI product loop**: connect → open → `query window` against an embedded/fixture
  SFTP server (no internet).
- Auth for this slice: password (and optional key path) via CLI/env; **no** OS keychain,
  mDNS, SMB, reconnect pool, or queue transfers (follow-up slices).

## Capabilities

### New Capabilities

- `sftp-provider`: SFTP-backed `VfsProvider` (browse/read), capabilities, error mapping.
- `remote-connect`: connect/disconnect a remote Location; mount lifecycle for SFTP roots.

### Modified Capabilities

- `locations`: Location kind / registry includes saved or connected remote SFTP roots;
  open navigates via MountTable to the SFTP provider (not LocalProvider-only).
- `vfs-provider`: conformance note that SFTP is a first-class provider with reduced
  capabilities (no watch).
- `helm-cli-ls` / workspace scripting: connect + list remote (delta as needed under
  existing CLI capability or document under `remote-connect`).

## Impact

- **Crates:** `helm-vfs` (provider + optional feature), `helm-core` (locations/commands),
  `helm-cli`, possibly `helm-testkit` / fixture SSH server, `helm-api` if command shapes
  change.
- **Deps:** `russh`, `russh-sftp` (and tokio runtime internally behind sync trait).
- **ADR:** SFTP as sync VFS over async russh; remote Location kind.
- **Follow-ups (not this change):** transfer (2b), reconnect pool (2c), keychain/TOFU (2d),
  SMB spike (3a), mDNS, connection-manager UI.

## Decision record

- ADR: [`docs/adr/0034-sftp-sync-provider-remote-locations.md`](../../../../docs/adr/0034-sftp-sync-provider-remote-locations.md)
