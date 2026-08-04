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

The command registry SHALL contain `file.copy_path`, which yields the path of
the active cursor entry as text for the caller to place on the clipboard. It
exists because `docs/ARCHITECTURE.md` §7.2 already documents copy-path as an
available command, and because the `vanilla-tc` keymap preset restores `Ctrl+P`
to it.

#### Scenario: The command is registered and enumerable

- **WHEN** the registry is enumerated
- **THEN** it includes `file.copy_path` with a title naming the copy-path
  behavior

#### Scenario: It yields the cursor entry's path

- **WHEN** `file.copy_path` is dispatched with a cursor resting on an entry
- **THEN** it answers with that entry's path as text

#### Scenario: An empty pane is refused, not guessed

- **WHEN** `file.copy_path` is dispatched with no cursor entry available
- **THEN** a typed error is returned and no path is produced
