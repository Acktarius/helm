## ADDED Requirements

### Requirement: Project place actions use the shared command catalog
The registry SHALL expose commands to reload project places for both panes (bypassing the discovery cache), to show a pane's project places file (navigating the captured pane to the project's `.helm` folder with the cursor on `places.toml`), and to add a project place to favorites by its stable identity. Their IDs and argument schemas SHALL be frozen with catalog snapshots before frontend wiring, in the favorites (`hotlist`) category and discoverable by the words project, places, favorites, bookmarks and hotlist. They SHALL have no default key bindings and reserve no chords. Availability SHALL report disabled setting, not-applicable route, no project, invalid project (show file stays available), missing favorites store and stale identity. All frontends and CLI SHALL execute them through the shared dispatch path.

#### Scenario: Reload is unavailable when disabled
- **WHEN** `navigation.project_places` is disabled
- **THEN** reload and add-to-favorites report unavailability naming the setting and do not perform discovery

#### Scenario: Show file works for an invalid project
- **WHEN** the pane's project file is malformed and show file is dispatched
- **THEN** the pane navigates to the project's `.helm` folder with the cursor on `places.toml` and the file is not modified

#### Scenario: Palette finds project actions
- **WHEN** the user searches the command palette for `project places`
- **THEN** the reload, show-file and add-to-favorites commands are listed with their availability
