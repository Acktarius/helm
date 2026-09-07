## ADDED Requirements

### Requirement: Settings composition matches the approved Appearance reference
The Config UI SHALL reproduce appearance-settings.png under the visual contract: modal dialog, left section navigation/search, content area, visual theme tiles, compact independent choices, sample listing and Done footer. It SHALL retain Appearance, Keymap, Tools and General, focus trapping, Escape dismissal, workspace-chord suppression and focus return. Small windows SHALL scroll content without hiding focused controls or the close action.

#### Scenario: Canonical Appearance view
- **WHEN** Settings opens in Daylight at the canonical measured viewport
- **THEN** its named regions match the reference within visual-contract tolerances and recorded corrections.

#### Scenario: Keyboard closure restores the workspace
- **WHEN** a keyboard user closes the redesigned dialog
- **THEN** focus returns to the invoking workspace target and no dialog chord changes pane state.

### Requirement: Visual appearance choices retain every supported setting
The principal theme tiles SHALL show Daylight for light, Night Helm for night-helm and System. An accessible labeled additional-themes disclosure SHALL expose Dark and expose it automatically when it is the stored choice. Density and icon size SHALL remain independently keyboard-operable with distinct focus/selection. Values SHALL persist through existing typed settings updates and the UI SHALL show only confirmed stored state as saved.

#### Scenario: Dark remains discoverable and selected
- **WHEN** stored theme is dark when Settings opens
- **THEN** the additional choice is visible and accurately selected without converting it to another theme.

#### Scenario: Appearance update is refused
- **WHEN** the settings store refuses a theme, density or icon-size write
- **THEN** the prior committed value remains selected and the typed failure is visible; the footer does not claim success.

#### Scenario: Rapid appearance choices settle honestly
- **WHEN** several choices complete out of order
- **THEN** the controls and sample reflect the final committed settings, not a stale completion.

### Requirement: Appearance includes a bounded live file sample
Appearance SHALL render a small labeled synthetic sample listing using the same theme, row-height and clamped icon-size roles as real rows. It SHALL demonstrate directories, file types, selection and independent cursor. It MUST NOT mount a live workspace, enumerate a directory, move a real cursor or save a second preview preference. Copy SHALL state that changes apply immediately.

#### Scenario: Density and icon size are independent in the sample
- **WHEN** a user picks compact density and large icons
- **THEN** the sample and actual panes use the same compact geometry and clamp while preserving their independent cursor/selection state.

#### Scenario: Preview has no file-side effect
- **WHEN** the user changes appearance repeatedly
- **THEN** the sample updates without directory enumeration or file operations.

### Requirement: Settings search navigates to existing controls
The sidebar search SHALL match existing setting labels and descriptive keywords case-insensitively across the four sections. Results SHALL name their setting and section, support keyboard navigation, and select/mount/focus the destination control on activation. Search MUST NOT read or index stored private values, execute a workspace command, arm key capture or replace the Keymap command filter. Empty queries SHALL restore normal section navigation; no matches SHALL show a clear no-results message.

#### Scenario: Search reaches a setting by keyboard
- **WHEN** a user searches for icon size and activates its result
- **THEN** Appearance opens and the icon-size choice group receives visible focus without changing its value.

#### Scenario: No result has a recovery path
- **WHEN** a search has no matching label or keyword
- **THEN** the UI shows no results and clearing the query restores the normal section view.

#### Scenario: Escape is handled locally first
- **WHEN** Escape is pressed with a nonempty settings query
- **THEN** the query clears without a workspace action; subsequent normal dismissal uses the modal lifecycle.

### Requirement: Other settings sections preserve editing contracts under the new design
Keymap, Tools and General SHALL use the shared visual form/nav language without losing any existing controls, validation, conflicts, resets or confirmation behavior. Immediate-apply footer wording SHALL be limited to fields with that behavior; explicit save flows SHALL remain explicit.

#### Scenario: Tool and safety values survive restyling
- **WHEN** editor/viewer or general/safety values are edited and reopened
- **THEN** the displayed values match the typed settings store and failures remain actionable.

#### Scenario: Keymap capture still captures rather than executes
- **WHEN** a chord is entered into an armed rebind field
- **THEN** the existing rebind/conflict contract applies and no underlying workspace command runs.
