## ADDED Requirements

### Requirement: Pattern-first multi-rename review

Ctrl+M SHALL focus the name pattern with the current names unchanged. The dialog SHALL expose folder, modified date, name, extension and counter insertion, a date format chooser, sequence examples, counter fields, case, optional find and replace with regex, reset, presets and the existing editor round-trip. The preview SHALL have space to compare names, highlight changes and show counts for all, changed and problematic rows. Individual destinations SHALL be editable and revalidated in the complete selection through core.

#### Scenario: Make a numbered series
- **WHEN** a user inserts a folder, modified date and counter and adjusts digits
- **THEN** the example sequence and live preview reflect the rules, with a choice of date formats and a count on the rename action

#### Scenario: Correct filtered issues
- **WHEN** a user filters to issues and corrects one name
- **THEN** the correction addresses its original row, other names continue following rules, and rename stays blocked until the full preview is valid

#### Scenario: Narrow window
- **WHEN** the dialog cannot fit the side-by-side layout
- **THEN** rules and results remain accessible with the same draft and actions
