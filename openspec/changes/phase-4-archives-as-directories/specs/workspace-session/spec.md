## ADDED Requirements

### Requirement: Enter mounts and navigates into allowlisted archives
`nav.enter` (and open-in-other-pane when the source cursor is on an archive) SHALL treat an extension-allowlisted archive file under the cursor as enterable: sniff magic, mount the archive provider on the workspace’s shared mount table at the archive’s absolute `VPath`, and navigate the target tab to that mount root. Plain non-directory files that are not allowlisted archives remain a no-op. A sniff failure MUST return a typed actionable error, MUST NOT leave a mount registered, and MUST leave the tab on its prior path.

#### Scenario: Enter zip navigates to archive root
- **WHEN** the cursor is on a valid `.zip` file and `nav.enter` executes
- **THEN** the tab’s path is the archive file’s `VPath` and listing shows the archive’s top-level members

#### Scenario: Enter with bad magic fails cleanly
- **WHEN** the cursor is on a `.zip`-named file whose content is not a zip and `nav.enter` executes
- **THEN** a typed error is returned, the tab path is unchanged, and no archive mount remains for that path

#### Scenario: Enter on ordinary file remains no-op
- **WHEN** the cursor is on a non-directory file whose extension is not in the archive allowlist and `nav.enter` executes
- **THEN** the tab path is unchanged and no error is raised

### Requirement: Parent out of archive root unmounts when unused
When the parent command navigates from an archive mount root to the archive’s parent directory, the workspace SHALL unmount that archive prefix if no tab’s current path remains under it.

#### Scenario: Parent from archive root unmounts
- **WHEN** a single tab is at a mounted archive root and parent executes
- **THEN** the tab navigates to the archive’s parent directory and the archive mount is removed

#### Scenario: Nested leave keeps outer mount
- **WHEN** a tab leaves an inner archive mount while another path still uses the outer archive mount
- **THEN** the outer mount remains registered
