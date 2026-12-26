## MODIFIED Requirements

### Requirement: Desktop icon preferences
The settings store SHALL default `ui.toolbar_icon_set` to `outline`. With no settings file, `ui.file_icon_set` SHALL be `system` on Windows and `outline` on other platforms. A settings file without the key SHALL load as `outline` on every platform, so an upgrade never changes the icons a user already sees. Both SHALL accept `linea`, `offset`, `prism`, `solid` and `system`. Only files SHALL accept `imported` and only with a nonempty `ui.icon_pack`. The store SHALL accept an empty `ui.folder_color` by default or a six-digit RGB hex color prefixed with #. The `ui.native_app_icons` flag SHALL default to true. The CLI SHALL support reading, dry runs and writes for each setting.

#### Scenario: Saving a pack and choosing it later
- **WHEN** a valid pack is stored and a separate settings update requests the imported file set
- **THEN** validation uses the stored pack and leaves the toolbar and unrelated fields unchanged

#### Scenario: Invalid artwork
- **WHEN** a pack has an unknown role or a path longer than 1024 characters, outside the 0 to 64 canvas or containing unsupported syntax
- **THEN** validation rejects the update without modifying the store

#### Scenario: First start on Windows
- **WHEN** Helm starts on Windows without a settings file
- **THEN** files use `system`, the toolbar uses `outline`, and saving writes both choices

#### Scenario: Upgrading an existing profile
- **WHEN** an existing settings file has no `ui.file_icon_set`, or has `outline`
- **THEN** files keep `outline` on every platform
