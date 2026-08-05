## ADDED Requirements

### Requirement: panel.toggle_hidden is a registered command

The command registry SHALL contain `panel.toggle_hidden`, taking no arguments,
which flips hidden-entry visibility for the active pane. It SHALL carry the
default binding `Ctrl+H` so the keymap, the palette, and the API all reach one
implementation.

#### Scenario: The command is registered and enumerable

- **WHEN** the registry is enumerated
- **THEN** it includes `panel.toggle_hidden` with a title naming hidden-entry
  visibility and its current binding

#### Scenario: Dispatching it changes what the pane lists

- **WHEN** `panel.toggle_hidden` is dispatched against a pane listing a
  directory that contains a hidden entry
- **THEN** the entry's presence in the pane's view flips, and the change is
  observable through the ordinary listing query

#### Scenario: It rejects arguments

- **WHEN** `panel.toggle_hidden` is dispatched carrying arguments
- **THEN** a typed validation error is returned and no state changes

### Requirement: file.copy_path is a registered command

The command registry SHALL contain `file.copy_path`, which resolves the active
cursor entry's path so a frontend can place it on the clipboard. It exists
because `docs/ARCHITECTURE.md` §7.2 already documents copy-path as an available
command, and because the `vanilla-tc` keymap preset restores `Ctrl+P` to it.

Registry commands dispatch through a path that returns no value, so the
capability is split the way `palette.open` and the other UI entry points are
(ADR-0051): the **command** is the bindable, palette-searchable entry point and
owns the decision of whether a path exists, while the **path text itself** is
read through a query. Core decides which entry the cursor is on; the shell
performs the clipboard write, which is a platform action and not core's to take.

The path SHALL be reachable through a query rather than reconstructed by a
frontend from a directory and a row name — a frontend joining path segments is
the path manipulation ADR-0017 places in core.

#### Scenario: The command is registered and enumerable

- **WHEN** the registry is enumerated
- **THEN** it includes `file.copy_path` with a title naming the copy-path
  behavior

#### Scenario: The cursor entry's path is readable as text

- **WHEN** a pane's cursor rests on an entry and that pane's cursor path is
  queried
- **THEN** the entry's full path is reported as text

#### Scenario: Dispatching it with a cursor entry succeeds

- **WHEN** `file.copy_path` is dispatched with a cursor resting on an entry
- **THEN** the command succeeds, and the same entry's path is what the query
  reports

#### Scenario: An empty pane is refused, not guessed

- **WHEN** `file.copy_path` is dispatched with no cursor entry available
- **THEN** a typed error is returned and no path is produced

#### Scenario: The query reports absence rather than an empty string

- **WHEN** a pane with no cursor entry has its cursor path queried
- **THEN** the result distinguishes "no entry" from a path, rather than
  reporting an empty or placeholder path
