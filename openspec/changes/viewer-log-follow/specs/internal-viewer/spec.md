## ADDED Requirements

### Requirement: Viewer can follow a growing file

The viewer SHALL offer a follow mode that keeps the end of a growing file in view without loading the whole file. Scrolling away from the end SHALL pause following; returning to the end SHALL resume it. Truncation and rotation SHALL be detected, reported, and followed by a restart at the new content. Providers without watch support SHALL report follow as unavailable.

#### Scenario: Appended lines

- **WHEN** another process appends lines while follow is on
- **THEN** the viewer window ends at the newest line

#### Scenario: Paused by scrolling

- **WHEN** the user scrolls up while follow is on
- **THEN** the window stays where the user scrolled while the file keeps growing

#### Scenario: Rotation

- **WHEN** the followed file is renamed and a new file is created with the same name
- **THEN** the viewer reports rotation and shows the new file from its start

### Requirement: Viewer filters lines by a pattern

The viewer SHALL show only lines that match, or only lines that do not match, a bounded regular expression. Filtering SHALL stream the file, report coverage while incomplete, and extend while following.

#### Scenario: Include filter

- **WHEN** the user filters a log for `ERROR`
- **THEN** the viewer shows only lines containing `ERROR` and reports how much of the file has been scanned

### Requirement: Viewing does not block writers

On Windows the viewer SHALL open local files with read, write and delete sharing.

#### Scenario: Writer keeps working

- **WHEN** a log is open in the viewer and its writer appends, renames or deletes it
- **THEN** the writer's operation succeeds
