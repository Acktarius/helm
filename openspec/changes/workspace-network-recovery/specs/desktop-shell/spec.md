## MODIFIED Requirements

### Requirement: The shell restores and persists the session store

The desktop shell SHALL resolve the platform `session.toml` and `connections.toml`
stores before restoring workspace tabs. It SHALL attach the connection and credential
stores and request core session restore with silent enabled auto-reconnect attempts. Core SHALL make local and catalogue tabs usable without waiting and publish live remote listings only after their matching provider is ready. A resolve, reconnect, or remote-tab restore failure MUST NOT abort startup: invalid local paths use a safe root, trustworthy remote destinations retain Unavailable routes, and reasons remain visible. On shutdown /
orderly close, the shell SHALL flush the session store when one is attached.

#### Scenario: Restart restores last panes

- **WHEN** the shell previously flushed a session with distinct left and
  right paths and is started again with that store available
- **THEN** the workspace panes open at those restored paths (or the safe
  root for an invalid local route or an Unavailable route for a known remote destination, with a visible reason)

#### Scenario: Restart reconnects a flagged remote before restoring it

- **WHEN** a session tab belongs to a reachable saved SFTP connection whose `auto_reconnect` is true
- **THEN** core reconnects it before publishing its live remote listing and the pane opens at the saved remote path while local tabs remain usable independently

#### Scenario: Missing session store still starts

- **WHEN** no `session.toml` exists at open
- **THEN** the shell starts with default dual-pane roots and no fatal error

### Requirement: Config-load failures are reported to the frontend

The shell SHALL make available to the frontend the reason each of its configuration stores failed to load — queue, settings, session, connections, keymap, hotlist, and discovery. It SHALL use the same connection reason for auto-reconnect and remote-tab restore failures. A user whose configuration failed or whose remote tab is unavailable MUST see an explanation somewhere in the window rather than silent working defaults, an apparently fresh store, or an unexplained local redirect.

Configuration resolution and load failures are shell facts and SHALL remain on the shell bridge. Connection attempts and remote restore outcomes are core decisions and SHALL be exposed through the shared core API; the bridge SHALL forward them into existing diagnostics without deriving connection state. Forwarding them MUST NOT introduce any decision into the bridge, which forwards and decides nothing.

#### Scenario: A malformed settings file is explained in the window

- **WHEN** the shell starts with an unparseable settings file
- **THEN** the shell opens with working defaults, and the reason — naming the file and the problem — is available to the frontend

#### Scenario: A malformed hotlist is explained in the window

- **WHEN** the shell starts with an unparseable hotlist file
- **THEN** browsing remains available and the reason — naming the hotlist file and the problem — is available to the frontend

#### Scenario: A failed remote restore is explained in the window

- **WHEN** a saved auto-reconnect or remote session tab cannot be restored
- **THEN** local browsing remains available, a known remote tab retains an Unavailable route, and a non-secret reason naming the connection or saved path is visible through the existing diagnostics surfaces

#### Scenario: A healthy start reports no reason

- **WHEN** every configuration store loads cleanly and every enabled remote restore succeeds
- **THEN** no failure reason is reported for any of them

#### Scenario: The bridge stays a forwarder

- **WHEN** the bridge module is inspected
- **THEN** it forwards these reasons without deriving, formatting or deciding any of them
