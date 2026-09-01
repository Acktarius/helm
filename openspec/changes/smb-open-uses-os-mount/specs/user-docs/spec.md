## MODIFIED Requirements

### Requirement: User docs describe SMB Open and saved shares

The user guide and networking operator docs SHALL describe Add network location
SMB Open as asking the OS to mount (`gio mount` on Linux) so the OS credential
dialog can appear, then navigating the active pane when that mount appears as a
network Location, honest failure when it does not, saving an SMB connection
without a password, and Connect at startup as a short OS remount rather than an
in-app SMB client.

#### Scenario: Guide names Open not Preview
- **WHEN** an operator reads the Add network location section
- **THEN** it documents Open as OS mount/auth, saved SMB rows, and connect-at-startup without claiming Helm mounted the share itself
