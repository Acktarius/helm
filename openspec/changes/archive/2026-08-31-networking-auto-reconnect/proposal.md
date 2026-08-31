## Why

Helm stores `auto_reconnect`, but desktop and CLI restore session tabs before they
reconnect saved SFTP locations. Remote tabs therefore fall back to a local root—and can
even open a same-shaped local path—without telling the user.

## What Changes

- Reorder workspace startup so saved SFTP auto-reconnect runs before session tabs are
  restored, using the existing connection, keychain, host-key, and mount paths.
- Make session restore treat the synthetic SFTP namespace as provider-owned: a remote
  saved path opens only through a matching live remote mount, never through a local
  path collision.
- Return bounded, secret-free reconnect and remote-tab fallback details while keeping
  startup usable at the safe local root.
- Surface failed remote restore in CLI stderr and the desktop's existing startup
  diagnostics UI.
- Add core, CLI, desktop, and fixture-backed product-loop coverage; update the
  networking/session documentation and record the startup-order decision.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `connection-manager`: require configured auto-reconnect to complete before saved
  session tabs are restored, while retaining best-effort startup semantics.
- `workspace-session`: require provider-safe SFTP tab restore and a visible, bounded
  report whenever a remote tab falls back.
- `desktop-shell`: surface connection-store, auto-reconnect, and remote-tab restore
  failures through the existing shell diagnostics UI.

## Impact

The change touches `helm-core` workspace/session/connection startup, `helm-cli`
workspace construction and fixture proof, `helm-desktop` startup/bridge diagnostics,
the diagnostics frontend, session and networking docs, and relevant OpenSpec/ADR
records. It changes no TOML schema, dependency, public command/query shape, SFTP
transport retry policy, or credential boundary.

## Decision record

This change is recorded as ADR-0091
(`docs/adr/0091-reconnect-before-remote-session-restore.md`).
