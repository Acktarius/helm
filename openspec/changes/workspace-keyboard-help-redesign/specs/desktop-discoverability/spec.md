## MODIFIED Requirements

### Requirement: Keyboard Help projects the complete live keymap
The desktop SHALL render a dedicated read-only Keyboard Help dialog from a fresh
full `Query::Commands` result on every open, including return from Keymap. Its
unfiltered command ID set SHALL equal the registry's unique ID set. Every row
SHALL show its live title and every active binding, or ordinary text No shortcut
when unassigned. Stable ID and raw category SHALL remain available through a
per-row Details disclosure instead of occupying default columns. Help SHALL NOT
execute row commands or contain a separately authored command/binding catalogue.

#### Scenario: Every registered command is represented
- **WHEN** Help opens with its registry loaded and filters cleared
- **THEN** its unique command ID set equals the registry's and every row shows all live bindings or No shortcut

#### Scenario: Reopened Help reflects a real rebind
- **WHEN** the user changes a binding through Config UI and reopens or returns to Help
- **THEN** Help shows the new chord and no longer teaches the displaced mapping

#### Scenario: Details are read-only
- **WHEN** a user opens the Details disclosure for Copy or Delete
- **THEN** the stable ID and raw category appear without dispatching that file command

### Requirement: Help search matches what the reference displays
Help search SHALL apply case-insensitive, trimmed, all-token matching across
title, stable ID, raw category, visible category and every current binding.
Chord spacing SHALL normalize so `Ctrl + U` and `Ctrl+U` find the same live
binding. Search, selected category and Without shortcuts SHALL intersect.
An empty query with other filters cleared SHALL show all commands in deterministic
registry order within stable presentation groups. The dialog SHALL expose a
labelled search field, polite settled result count, semantic group/list structure,
explicit loading/error/empty-registry/no-results states and always-reachable
close controls. Counts SHALL NOT claim zero while commands are loading.

#### Scenario: A live chord finds its command
- **WHEN** the user searches for F5 or an alternate chord such as Ctrl+PgUp
- **THEN** Help shows each command carrying that live binding

#### Scenario: Multiple tokens narrow across fields
- **WHEN** tokens occur across a command's title, ID, categories or bindings
- **THEN** that command remains only when every token matches at least one searchable field

#### Scenario: Spaced chords match
- **WHEN** the user searches Ctrl + U or Ctrl+U
- **THEN** both searches include the same command carrying that binding

#### Scenario: Filters intersect and can be recovered
- **WHEN** category and Without shortcuts restrict a search to zero matches
- **THEN** Help retains the query and offers Clear search for only the query and Reset filters for all restrictions

## ADDED Requirements

### Requirement: Help categories are stable and complete
Help SHALL present fixed navigation order All commands, Files, Navigation, Panes,
Selection, Tabs & history, Locations, Interface. File SHALL map to Files; Panel
to Panes; Cursor/Selection to Selection; Tabs/History to Tabs & history; Hotlist
to Locations; Palette/Ui to Interface; Navigation to Navigation. A presentation
override SHALL map `connections.*` into Locations before filtering/counting,
without changing core metadata. Unknown categories SHALL remain reachable in
labelled fallback groups. A command SHALL appear only once. Category counts
SHALL reflect current search/unassigned filters before selected-category
restriction. Changing categories SHALL preserve search and unassigned filters
and SHALL NOT reorder the navigation.

#### Scenario: Panes selection keeps navigation still
- **WHEN** the user selects Panes after browsing All commands
- **THEN** Panes remains fourth in the navigation and only matching pane commands appear

#### Scenario: Unknown and connection commands are not lost
- **WHEN** the registry includes an unknown category and Navigation-classified connection commands
- **THEN** unknown entries have a fallback group and connections appear once in Locations with raw categories retained in details

#### Scenario: Without shortcuts retains unassigned actions
- **WHEN** Without shortcuts is enabled
- **THEN** only commands with zero current bindings remain, with ordinary No shortcut text and a customization route

### Requirement: Help loading and failure states support recovery
Before registry data is usable, Help SHALL disable search, categories and
customization with no focus styling on disabled controls, while retaining
usable dismissal. Loading SHALL show Loading shortcuts; a failed query SHALL
show Could not load shortcuts, Retry and collapsed technical detail. A successful
empty registry SHALL show No commands available with Reload commands, distinct
from No matching commands after filtering. Retry/Reload SHALL preserve filters
and request fresh data. Obsolete completions SHALL NOT replace newer results or
update a dismissed dialog. Focus SHALL remain on an enabled control and SHALL
NOT jump from a user-chosen control when a request completes.

#### Scenario: Initial loading preserves dismissal
- **WHEN** Help opens before its registry resolves
- **THEN** Done is focusable, disabled search has no focus outline and no zero-count announcement occurs

#### Scenario: Error retry preserves filters
- **WHEN** loading fails and Retry is activated
- **THEN** Help retries through its loading state, preserves filters and reports the eventual result without stale overwrite

#### Scenario: Empty registry is not empty search
- **WHEN** the registry response succeeds with zero commands
- **THEN** Help offers Reload commands rather than asking the user to change a search query

### Requirement: Help remains readable across desktop sizes and themes
Help SHALL use the workspace-refresh Daylight/Night visual language with an
always-visible header/search/footer and a separately scrolling result area.
Below 1000px viewport width a labelled category selector SHALL replace the sidebar.
Long action titles and alternative bindings SHALL wrap without horizontal
scrolling. Close/recovery controls SHALL remain reachable in short windows and
at 200% text scale. All four supported theme choices and both System resolutions
SHALL preserve readable text, keycaps, checked state and distinct keyboard focus.

#### Scenario: Narrow Help retains its controls
- **WHEN** Help is opened in a 960×720 window
- **THEN** category selection is above results, the body scrolls and search/customization/dismissal controls remain visible

#### Scenario: Long bindings and large text stay usable
- **WHEN** an action has long alternative chords or text is enlarged to 200 percent
- **THEN** rows wrap and all controls remain reachable without horizontal scrolling
