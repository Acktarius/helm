## ADDED Requirements

### Requirement: Cloud remotes register as remote Locations
A mounted rclone remote SHALL register a Location of kind remote with unknown capacity. Its id SHALL be derived deterministically from the rclone configuration path, the remote name and the root, so that remotes with the same name in different configuration files never share an id. A direct connect SHALL be labelled `<remote>:` followed by the root when there is one. A saved connection SHALL be labelled with its nickname. Cached availability SHALL follow the SFTP rules: mounted is Available, a saved but disconnected remote is Unknown, and a mount whose bridge stopped is Unavailable. Availability SHALL be computed without I/O.

#### Scenario: Same remote name in two configurations
- **WHEN** remote `drive` is connected from two different configuration files
- **THEN** the two Locations have different ids

#### Scenario: Saved cloud connection uses its nickname
- **WHEN** saved connection `Team Drive` for remote `td` connects
- **THEN** its Location label is `Team Drive`, its kind is remote, and both capacity values are absent
