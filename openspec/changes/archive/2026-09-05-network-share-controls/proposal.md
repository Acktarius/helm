## Why

Connecting one SMB share hides its server in Places, leaving no route to other shares or a Disconnect action. Worse, hostname-only fallback can open a different share from the one requested; setup also saves or connects differently depending on protocol.

## What Changes

- Match SMB endpoints by exact structured server/share identity across open, saved status and reconnect.
- Keep servers visible beside connected shortcuts and provide bounded, explicit share browsing with manual-entry fallback.
- Add per-share OS-assisted disconnect, respecting busy operations, platform capabilities and affected pane state.
- Make network setup Connect and open for SMB and SFTP, with explicit saving, startup dependency, address parsing, preserved drafts and SFTP trust handling.
- Add accessible keyboard navigation and share action menus; use readable network addresses instead of OS implementation paths.
- Prove shared behavior through CLI fixtures and desktop input through the existing native harness.

## Capabilities

### New Capabilities
- `network-share-controls`: explicit bounded server share browsing and per-share lifecycle through OS facilities and shared product commands.

### Modified Capabilities
- `locations`: distinguish server discovery from share identity and retain server access after mounts.
- `assisted-network-mount`: exact endpoint matching for SMB Open and OS-assisted per-share lifecycle.
- `desktop-connections`: consistent Connect and open/setup saving and per-share controls.
- `connection-manager`: saved SMB connected state and reconnect must match the exact share.
- `desktop-overlays`: server/share menu composition and the unified setup completion contract.
- `desktop-discoverability`: rename the visible manual setup action to Connect to server.
- `user-docs`: document the visible connect, save, browse and disconnect behavior.

## Impact

Platform mount metadata/adapters, core locations and connection orchestration, helm-api command/query contracts and snapshots, CLI and TUI consumers, desktop Places/dialog/connection manager and generated types, docs and tests. Keep OS-owned SMB credentials and the existing local file provider; no in-app SMB protocol provider. API additions require deliberate snapshot updates and compatibility notes. The approved review is the design input; implementation does not require repeating its approval.

## Decision record

This change is recorded as ADR-0095 (docs/adr/0095-os-assisted-smb-lifecycle-uses-exact-share-identity.md).
