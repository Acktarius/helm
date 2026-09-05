## ADDED Requirements

### Requirement: Saved SMB state refers to its exact share
The saved connection query SHALL report connected state and mounted Location id only for that saved entry's exact canonical SMB endpoint. Saving and disconnecting SHALL remain independent: disconnect retains the saved record and deleting a shortcut does not implicitly unmount.

#### Scenario: A sibling mount does not connect a saved entry
- **WHEN** Public is saved and only Storage is mounted on the same server
- **THEN** Public reports disconnected and remains connectable

#### Scenario: Retained shortcut after disconnect
- **WHEN** a saved SMB share disconnects successfully
- **THEN** its saved fields remain available for an explicit reconnect
