## MODIFIED Requirements

### Requirement: Disconnect is available for connected locations
The overlay SHALL offer disconnect for connected SFTP locations and eligible SMB shares, dispatching the shared product operation appropriate to the mount and refreshing status from a fresh query. Busy and OS-denied operations SHALL retain truthful status and display an actionable error. Removing a saved location SHALL remain a separate action.

#### Scenario: Disconnect round-trip
- **WHEN** the user disconnects an eligible connected entry
- **THEN** the disconnect command runs and the refreshed list shows it disconnected while retaining its saved record

#### Scenario: Unsupported OS mount
- **WHEN** the mount cannot be disconnected through the current platform facility
- **THEN** the UI explains the limitation instead of dispatching the SFTP-only removal path or reporting success

## ADDED Requirements

### Requirement: Connect to server has one primary completion rule
The manual/discovered setup dialog SHALL use Connect and open as its primary action for SMB and SFTP, preserving the invoking pane. Saving SHALL be an explicit unchecked-by-default choice. New saved locations SHALL receive an editable generated name. Editing an existing saved SMB location SHALL preserve its exact saved nickname as a read-only Name and restore its startup preference. Startup connection SHALL require saving. Save only SHALL remain available for setup without connecting. SMB credentials SHALL remain OS-owned; SFTP SHALL preserve existing credential/keychain and host-key verification semantics, including mismatch refusal.

#### Scenario: Connect without saving
- **WHEN** the user connects a valid endpoint without selecting Save this location
- **THEN** the connection opens in the invoking pane and no saved shortcut is created

#### Scenario: Save only
- **WHEN** the user chooses Save only
- **THEN** non-secret connection details are saved without connecting or changing the pane, and the dialog remains open with “Saved. Not connected.”

#### Scenario: Startup requires persistence
- **WHEN** Save this location is unchecked
- **THEN** startup connection cannot remain enabled or silently appear to be saved

#### Scenario: SFTP trust refusal
- **WHEN** SFTP reports a changed host key
- **THEN** the dialog refuses the connection without an accept-any-key action and preserves editable non-secret fields

### Requirement: Setup starts with an address and preserves drafts
Manual setup SHALL initially focus Server or address and accept explicit SMB/UNC/SFTP addresses without a separate Fill fields action. Bare hosts SHALL retain an explicit editable protocol choice. SMB SHALL provide share browsing and manual entry. SFTP SHALL put Port and Starting folder under Advanced. Switching protocol SHALL retain each protocol's draft; parse or connection errors SHALL not erase entered fields. Cancel and the primary action SHALL share the footer, and OS commands SHALL live in details.

#### Scenario: Paste a complete address
- **WHEN** the user pastes a supported complete address
- **THEN** the visible editable fields reflect that endpoint without requiring Fill fields

#### Scenario: Switch protocol and return
- **WHEN** the user enters SFTP values, switches to SMB, then returns to SFTP
- **THEN** their SFTP draft is retained

#### Scenario: Discovered server prefill
- **WHEN** setup starts from a discovered server
- **THEN** server/protocol are prefilled and the first missing share or username receives focus
