## ADDED Requirements

### Requirement: Docs describe assisted NAS mount workflow
Product documentation SHALL describe how to mount an SMB (or NFS) share with
the OS on Linux, macOS, and Windows, then list and open it in Helm as a
network Location (`query locations` / `locations.open`), contrasting this
with in-app SFTP (`locations.connect`).

#### Scenario: Running-helm covers assisted mount
- **WHEN** an operator follows `docs/running-helm.md` assisted-network section
- **THEN** they can mount a share outside Helm, see `kind=network` in
  `query locations` (or `helm-cli drives --kind network`), and open it into a
  pane
