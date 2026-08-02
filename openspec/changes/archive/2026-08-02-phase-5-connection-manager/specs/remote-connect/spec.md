## ADDED Requirements

### Requirement: Nickname connect uses remote-connect mount path
Resolving a saved connection nickname and connecting MUST produce the same
mount outcomes as a successful `locations.connect` with equivalent host, port,
username, remote_root, and keychain-backed password — including Location
registration and MountTable mount. This requirement does not alter
reconnect-with-backoff or mid-transfer resume semantics for an already-mounted
session.

#### Scenario: Nickname connect equivalent to param connect
- **WHEN** a saved sftp nickname is connected successfully
- **THEN** the resulting remote Location is openable and listable under the
  same rules as a `locations.connect` mount
