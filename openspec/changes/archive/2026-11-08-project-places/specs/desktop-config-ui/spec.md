## ADDED Requirements

### Requirement: Config UI controls project places
The Config UI SHALL expose a keyboard-operable toggle for `navigation.project_places` in the section that holds navigation settings, initialized from the typed settings query and written through the shared typed update path. The change SHALL take effect without restart. Its description SHALL state that project places are read from `.helm/places.toml` in local folders and only navigate. Sidebar search SHALL match it by project, places, `.helm` and favorites. A failed write SHALL keep the prior acknowledged value and show the error.

#### Scenario: Toggle disables the Project section immediately
- **WHEN** the user turns project places off in the Config UI and opens the Favorites picker inside a project
- **THEN** no Project section appears and the setting reads back as disabled after restart

#### Scenario: Setting is findable
- **WHEN** the user types `.helm` in the Config UI sidebar search
- **THEN** the project places toggle is listed with its section
