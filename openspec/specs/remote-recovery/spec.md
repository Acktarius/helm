# remote-recovery Specification

## Purpose
TBD - created by archiving change workspace-network-recovery. Update Purpose after archive.

## Requirements

### Requirement: Unavailable remote routes preserve destination intent
Core SHALL represent a known remote destination that cannot currently be listed as Unavailable, retaining endpoint identity, relative path, cause and intended cursor/selection/scroll. A bounded last-loaded window MAY remain visible as stale context within the existing listing-window limit, but MUST NOT act as a live listing or accept file operations. Persisted state SHALL contain destination and basename intent, never stale rows or EntryIds. Forgetting a saved record MUST NOT erase an open remote route.

#### Scenario: Connection drops after listing
- **WHEN** a connected remote pane loses its provider
- **THEN** the pane retains its remote breadcrumb and bounded stale context, labels it unavailable and disables operations on the stale entries

#### Scenario: Restart has no cached listing
- **WHEN** a trusted remote route restores without a reachable provider
- **THEN** it shows the destination and recovery action without inventing cached files or substituting a local directory

#### Scenario: Reconnect restores the intended folder
- **WHEN** the matching endpoint reconnects and its retained relative directory can be listed
- **THEN** the same tab becomes live and only basenames found in that directory rebind; a late completion cannot replace a subsequently changed route

### Requirement: Recovery actions follow the actual cause and provider
Unavailable routes SHALL distinguish deliberate disconnect, missing credentials, rejected trust, unreachable host, missing folder and access denied. Deliberate disconnect SHALL stay disconnected until explicit connect. Missing-folder and denied-folder errors SHALL offer a valid parent or location action without retrying authentication or redirecting silently. SFTP retry controls SHALL address the provider-owned attempt; SMB SHALL offer explicit remount without claiming offset resume.

#### Scenario: Deliberate disconnect
- **WHEN** the user disconnects a location with an open tab
- **THEN** its tab retains destination intent with Connect and does not immediately reconnect

#### Scenario: Permission failure
- **WHEN** a live server refuses access to a folder
- **THEN** the pane reports access denied and offers an explicit parent/location action without a connection retry loop

#### Scenario: Interrupted SMB transfer
- **WHEN** an SMB mount disappears during copying
- **THEN** the route offers remount and the job shows its actual failed or attention state without promising to resume bytes
