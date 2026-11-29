## ADDED Requirements

### Requirement: Desktop multi-rename dialog exposes presets, token hints, and external-editor round-trip
The desktop Multi-Rename dialog SHALL provide controls to load, save, and delete named presets, insert documented date/slice/parent/EXIF tokens into the mask input, and launch/reload the external-editor bulk-name workflow while displaying live preview validation and collision states.

#### Scenario: Loading a saved preset updates live preview in the dialog
- **WHEN** a user selects a saved preset in the desktop Multi-Rename dialog
- **THEN** all rule inputs populate from core and the live preview table updates without writing to disk
