## ADDED Requirements

### Requirement: Type-to-jump mode is a typed persistent setting
Settings SHALL expose filename quick-search modes for plain typing, Ctrl+Alt typing and Off, with plain typing as the default for absent values. Malformed values SHALL produce the existing actionable settings error. Changing the mode SHALL take effect in existing frontend sessions and round-trip through checked-in example settings and the public settings API.

#### Scenario: Existing settings adopt the chosen default
- **WHEN** a valid existing settings file omits the type-to-jump mode
- **THEN** plain typing is effective without requiring a migration

#### Scenario: Mode changes and invalid values
- **WHEN** a valid mode is saved or an invalid mode is supplied
- **THEN** the valid mode persists and takes effect, while the invalid value is refused without replacing settings
