## Why

Phase 5 already ships Locations, SFTP connect/transfer/reconnect, keychain
credentials, assisted NAS, and mDNS discovery — but saved nicknamed remotes
(persist, palette “connect nas-media”, optional auto-reconnect on open) remain
deferred. This is the last Phase 5 slice that makes remotes daily-driver
without re-typing host/user every session, while keeping secrets out of Helm
config.

## What Changes

- Add a **saved connections** store: nickname, kind, host, port, username,
  optional remote_root, optional auto_reconnect — persisted as TOML under the
  platform data dir (plus a repo `.example`). **No passwords** in the file
  (keychain only).
- Core command ids: `connections.list` / `connections.save` /
  `connections.delete` / `connections.connect` (by nickname → existing SFTP
  mount path).
- `helm-cli connections` CRUD + connect-by-nickname; workspace open optionally
  auto-connects entries marked `auto_reconnect` (best-effort; opt-out flag).
- Docs + MVP-PLAN Phase 5 exit notes (connection manager shipped at CLI/core;
  heavy UI chrome still post-MVP). ADR for store location + secret boundary.
- Fixture-backed product loop (`forge e2e run`).

**Not in this change:** desktop/TUI connection-manager chrome; in-app SMB
saved kinds; connection pooling; continuous mDNS browse; storing secrets in
TOML.

## Capabilities

### New Capabilities

- `connection-manager`: Saved remote connection model + TOML persistence;
  list/save/delete/connect-by-nickname; optional auto-reconnect on workspace
  open; CLI + command-registry surface; no secrets in config.

### Modified Capabilities

- `command-registry`: Register `connections.*` command ids with schemars args
  and palette-friendly titles.
- `remote-connect`: Connect-by-nickname resolves a saved entry into the
  existing SFTP connect path (keychain password); auto-reconnect on open is
  best-effort orchestration over that path — not a change to mid-transfer
  session reconnect.

## Impact

- **Crates:** `helm-core` (store module, commands, workspace wiring),
  `helm-cli` (subcommand + e2e), optionally `helm-platform` path helper for
  `connections.toml`; docs/ADR/MVP-PLAN.
- **Downstream:** frontends can later bind palette to `connections.connect`;
  P2 done via `helm-cli`.
- **Deps:** `toml` / `serde` already used for keymap — no new DB.

## Decision record

This change is recorded as ADR-0040
(`docs/adr/0040-connection-manager-toml-keychain.md`) — saved connections TOML
under data_dir; secrets stay keychain; CLI/core vs UI chrome.
