## ADDED Requirements

### Requirement: Enter mounts sevenz archives
`nav.enter` (and open-in-other-pane when the source cursor is on an archive) SHALL treat a valid `.7z` file under the cursor as enterable: sniff magic, mount the sevenz provider on the shared mount table at the archive’s absolute `VPath`, and navigate to that mount root.

#### Scenario: Enter 7z navigates to archive root
- **WHEN** the cursor is on a valid `.7z` file and `nav.enter` executes
- **THEN** the tab’s path is the archive file’s `VPath` and listing shows the archive’s top-level members

### Requirement: Rar enter respects unrar feature
When the `unrar` feature is enabled, Enter SHALL mount rar archives the same way as other allowlisted archives after successful sniff. When the feature is disabled, Enter on a `.rar` file MUST NOT mount and MUST return a typed actionable error (or remain a non-archive no-op consistent with non-allowlisted files), without leaving a mount.

#### Scenario: Feature off does not mount rar
- **WHEN** the default build has no `unrar` feature, the cursor is on a `.rar` file, and `nav.enter` executes
- **THEN** no rar mount remains registered for that path and the tab does not navigate into a rar provider
