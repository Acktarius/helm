## Why

`helm-tui` cannot yet manage saved remote connections, and its registered
connection-manager command is unreachable because the terminal frontend does
not render the shared Ctrl+P command palette. V2-c needs both surfaces so a
plain-terminal user can save, trust, connect, open, disconnect, and remove an
SFTP location without leaving Helm.

## What Changes

- Add a bounded, keyboard-driven TUI command palette over the existing command
  query and dispatch path.
- Add a full-screen TUI connection manager for saved SFTP connections, including
  create/edit/save, connected and credential status, connect-and-open,
  disconnect, refresh, and confirmed delete.
- Reuse the existing keychain path for first-time passwords and the typed
  host-key errors for TOFU acceptance and mismatch refusal.
- Attach the normal connections store when `helm-tui` opens, while keeping
  browse available and surfacing store failures.
- Prove the workflow through the release-shaped PTY binary against Helm's
  isolated SFTP fixture, including persisted non-secret fields and mismatch
  refusal.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `helm-tui`: Add the shared command-palette presentation and the complete
  saved-connection workflow to the terminal frontend.

## Impact

The main changes are within `apps/helm-tui`, its integration and PTY tests, and
the `helm-tui` capability spec. TUI shell startup will use the existing
`ConnectionStore`, frontend API commands and queries, OS credential store, and
SFTP known-hosts behavior. User and V2 progress documentation will be updated.
No new dependency, provider, persisted schema, or frontend API type is planned.

No ADR — non-architectural change
