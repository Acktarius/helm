## ADDED Requirements

### Requirement: Cross-mount copy includes SFTP mounts
A copy job whose source and destination resolve to different mounts MUST succeed
when one mount is local and the other is an `SftpProvider`, provided both
providers advertise the required read/write capabilities. The job MUST go through
the ordinary Engine path (plan → execute via VFS), not a side-channel SFTP client.

#### Scenario: Local to SFTP copy settles
- **WHEN** a copy job is submitted from a LocalProvider path to an SFTP mount path
- **THEN** the job reaches a successful terminal state and the destination bytes
  match the source

#### Scenario: SFTP to local copy settles
- **WHEN** a copy job is submitted from an SFTP mount path to a LocalProvider path
- **THEN** the job reaches a successful terminal state and the destination bytes
  match the source
