## ADDED Requirements

### Requirement: The Favorites picker shows a Project section
When the invoking pane has an active project, the desktop Favorites & folders picker SHALL render project results in a Project section headed with the project root folder name, with the full root path available through keyboard-accessible details. Each row SHALL show its label, its project-relative target and restrained group text, and carry a Project badge and an accessible name that identifies it as a project place. A Project filter SHALL appear only while the invoking pane has an active or invalid project. A pending status SHALL show a single quiet checking line without reserving space for rows; an invalid status SHALL show one warning row whose disclosure lists the diagnostics and offers Show places file. Rows SHALL offer the picker's Open modes, Copy path and Add to favorites. Link-refused, missing and stale errors SHALL appear next to the activated row while preserving the query and picker. Other favorites surfaces that consume the shared folder query, including the toolbar quick menu of `favorites-quick-access`, SHALL present project results as a separately labeled Project section and SHALL NOT mix them into saved favorites.

#### Scenario: Project section is labeled with its root
- **WHEN** the picker opens for a pane inside `/work/helm` with a valid project file
- **THEN** a Project section named `helm` lists its places with relative targets and a Project badge after the favorites

#### Scenario: Malformed file does not block the picker
- **WHEN** the invoking pane's project file is invalid
- **THEN** favorites, recents and open tabs work normally and one warning row reveals the diagnostics and Show places file

#### Scenario: Refused link keeps the picker open
- **WHEN** the user activates a project place whose target traverses a symbolic link
- **THEN** the pane is unchanged, the refusal is shown next to that row and the query remains editable

#### Scenario: Add to favorites from a project row
- **WHEN** the user chooses Add to favorites on a project row
- **THEN** persisted-success feedback appears only after the favorites store saves and the row gains a Favorite badge

### Requirement: Project section has native acceptance
The desktop SHALL prove the Project section through the existing native harness against a fixture project: discovery after navigation, search, every Open mode, Add to favorites, invalid-file warning, link refusal and the disabled setting, asserting domain state rather than printed success. Visual acceptance SHALL cover the Project section in Daylight and Night at 1280×800 and 1024×768 with the same bounds as the favorites picker.

#### Scenario: Native project navigation
- **WHEN** the native fixture opens a project place from the picker into the other pane
- **THEN** the other pane lists the target folder and the source pane's folder, selection and focus are asserted unchanged
