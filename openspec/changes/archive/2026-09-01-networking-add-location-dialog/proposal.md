## Why

Helm can already save SFTP connections and hand SMB shares to the operating system, but manual setup is split across separate dialogs and SMB is reachable only from discovery. Users need one visible, keyboard-complete way to add either supported network-location type.

## What Changes

- Add an **Add network location** action to the desktop Locations menu.
- Add one modal with an explicit SFTP/SMB type selector and only the fields for the selected type.
- Accept `sftp://`, `smb://`, and UNC input as an optional shortcut that fills the visible fields without hiding them.
- Reuse the existing secret-free SFTP save flow and the existing core-owned SMB assistance preview/copy/open flow.
- Route discovered SFTP and unmounted SMB candidates into the same typed dialog with safe prefills.
- Keep the flow keyboard-complete, validate before dispatch, preserve actionable errors, and document the manual-add path.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-overlays`: Add the unified manual network-location entry point and route supported discovery candidates through it.
- `desktop-discoverability`: Make manual network-location setup visible from the pane-anchored Locations menu.

## Impact

The change is limited to the desktop frontend, its existing autorun/e2e proof, the two affected capability specs, and user documentation. It changes no Rust API shape, credential contract, mount ownership, or dependency. SFTP remains Helm-owned and secret-free on disk; SMB remains an OS-owned handoff. The design follows existing overlay controllers and shell styling; no separate high-risk design surface is introduced.

No ADR — non-architectural change
