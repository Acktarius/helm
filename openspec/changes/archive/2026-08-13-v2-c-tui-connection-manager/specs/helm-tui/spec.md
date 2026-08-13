## ADDED Requirements

### Requirement: The TUI presents the shared command catalog through Ctrl+P
The TUI SHALL open a full-screen command palette only after the composed keymap
resolves input to `palette.open` and that UI-entry command succeeds. It SHALL
read commands through the bounded frontend command query, filter and page the
queried catalog, show current bindings, and dispatch the selected command
through the ordinary command path. Commands whose required arguments have no
TUI prompt MUST fail visibly rather than receive invented values or report
success.

#### Scenario: Palette opens the connection manager
- **WHEN** the user presses Ctrl+P, filters to Open Connection Manager, and confirms it
- **THEN** `palette.open` and `connections.manager_open` run through the shared command path and the full-screen connection manager opens

#### Scenario: Unsupported arguments fail honestly
- **WHEN** a palette selection requires arguments for which the TUI has no interaction
- **THEN** the command is rejected with its typed reason and no domain state is reported changed

#### Scenario: Palette remains bounded across resize
- **WHEN** the palette contains more commands than the visible terminal rows or the terminal is resized
- **THEN** it queries and renders a non-zero bounded window, or shows an actionable minimum-size message without issuing a zero-length query

### Requirement: The TUI attaches and diagnoses the saved-connections store
`helm-tui` SHALL resolve and attach the same default or injected
`ConnectionStore` policy used by the other frontends when opening its workspace.
A store-resolution or load failure MUST NOT prevent browsing and MUST remain
visible to the connection manager instead of becoming a silent empty list.

#### Scenario: Missing store starts empty
- **WHEN** the TUI opens with a valid connections path whose file does not exist
- **THEN** browsing remains available and the manager shows an empty fresh connection list

#### Scenario: Malformed store does not masquerade as empty
- **WHEN** the configured connections file contains malformed TOML
- **THEN** browsing remains available and the manager reports the typed load failure rather than a fresh empty list

### Requirement: The TUI manages saved connections through core commands
The full-screen connection manager SHALL show nickname, kind, endpoint, remote
root, auto-reconnect, connected state, and credential-on-file state from a fresh
`Query::Connections`. It SHALL support create, edit, save, refresh, confirmed
delete, disconnect, and open through the existing connection and location
commands. Every successful mutation MUST be followed by a fresh query, and row
selection SHALL reconcile by nickname when possible.

#### Scenario: Save and edit refresh the queried row
- **WHEN** the user creates or edits a valid SFTP form and saves it
- **THEN** `connections.save` is dispatched and a fresh connection query shows the persisted non-secret fields

#### Scenario: Delete requires confirmation
- **WHEN** the user requests deletion of a saved connection
- **THEN** no deletion occurs until the user confirms, after which `connections.delete` runs and a fresh query no longer contains the nickname

#### Scenario: Connected entry disconnects through its location id
- **WHEN** the user disconnects a connected saved entry
- **THEN** `locations.disconnect` runs with the queried location id and a fresh query shows the entry disconnected

### Requirement: Connect uses the keychain and opens the remote pane
For an entry with a credential on file, Connect SHALL dispatch
`connections.connect` without a password. For an entry without one, Connect
SHALL collect a transient password and dispatch `locations.connect` with
`store_password: true`. After connect succeeds, the TUI SHALL refresh the
connection record and dispatch `locations.open` for its location id and the
active pane. A failed Open MUST leave the manager visible with the connected
state and error.

#### Scenario: Stored credential connects and opens
- **WHEN** the user connects an entry whose query reports a credential on file
- **THEN** `connections.connect` carries no password, the refreshed entry becomes connected, and its remote location opens in the active pane

#### Scenario: First-time password is stored outside the connections file
- **WHEN** the user connects an entry without a credential and submits a valid password
- **THEN** `locations.connect` stores the password through the credential store, the refreshed entry reports the credential, the remote opens, and the connections TOML contains no secret

#### Scenario: Open failure preserves connected truth
- **WHEN** connect succeeds but opening the resulting location fails
- **THEN** the manager remains open showing the refreshed connected entry and the typed open error

### Requirement: Host-key prompts preserve the trust boundary
The TUI SHALL derive first-seen and mismatch behavior only from structured
host-key error kinds. A first-seen key SHALL show host and port and allow
accept-and-retry with the exact pending connection and
`accept_new_host_key: true`. A mismatch SHALL show a refusal with no accept
action. The visible password draft SHALL clear after submit, and all pending
secret state MUST clear after success, mismatch, failure, abort, or manager
close.

#### Scenario: First-seen key accepts and retries
- **WHEN** a connect attempt returns `HostKeyUntrusted` and the user accepts
- **THEN** the TUI retries the same connection with accept-new enabled and clears the pending secret after the attempt completes

#### Scenario: Changed key cannot be accepted
- **WHEN** a connect attempt returns `HostKeyMismatch`
- **THEN** the TUI explains the refusal, offers no accept action, and clears pending secret state

#### Scenario: Abort clears a first-time secret
- **WHEN** the user aborts a password or first-seen host-key prompt
- **THEN** the manager returns to its list without dispatching a trusted retry and retains no pending password

### Requirement: Connection failures preserve an honest last-good result
The TUI SHALL retain at most the last successful bounded connection result when
a later query or action fails, mark retained data stale, and show the new typed
error. Nested password, host-key, and delete prompts SHALL own input until they
are resolved or cancelled.

#### Scenario: Refresh failure keeps marked context
- **WHEN** the manager has rendered a successful query and a later refresh fails
- **THEN** the prior bounded rows remain visible as stale beside the current error and are not presented as fresh state

#### Scenario: Nested prompt blocks manager shortcuts
- **WHEN** a password, host-key, or delete prompt is active
- **THEN** unrelated manager and pane commands do not execute until that prompt is resolved or cancelled

### Requirement: The real TUI binary proves the connection workflow
The change SHALL include an executable pseudo-terminal product loop through the
release-shaped `helm-tui` binary and an isolated SFTP fixture. The loop SHALL
drive Ctrl+P, manager open, save, first-time password, TOFU accept, connect and
remote open, disconnect, delete, and mismatch refusal through production input
and dispatch paths. It MUST assert remote listing content, queried connection
transitions, secret-free persisted TOML, and the absence of an accept route for
the mismatch so a no-op UI or handler cannot pass.

#### Scenario: PTY loop proves domain effects and trust refusal
- **WHEN** the connection-manager product loop runs with isolated stores, known-hosts, credentials, queue, settings, and SFTP data
- **THEN** the real binary opens the remote fixture, observes the required lifecycle states, leaves only non-secret connection data, refuses the changed key, and exits successfully
