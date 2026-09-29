## ADDED Requirements

### Requirement: Place commands are registered and headless
The registry SHALL expose the following, with argument schemas frozen by catalog snapshots before frontends are wired:
- adding a pair from both panes' captured active folders
- adding or editing a pair from explicit targets
- setting or clearing a target's preset
- activating a pair with mode and swap arguments
- opening a group as tabs in a captured pane, with truncation acceptance
- Undo open

`hotlist.add` and `hotlist.go` SHALL remain the entry IDs for adding and activating favorites, including pairs. The frozen schema SHALL decide whether any other place action is a new ID or an argument of those IDs.

Availability SHALL explain these cases:
- Add both panes is unavailable when either active route lacks a durable folder target.
- Open group as tabs is unavailable for an empty group.
- Undo open is unavailable without a receipt.

Every place action SHALL run through the shared dispatch path from the CLI, the desktop and the TUI. The actions SHALL be discoverable with the words favorites, bookmarks, hotlist, pair, both panes and tabs.

#### Scenario: CLI drives every place action
- **WHEN** the CLI adds a pair from both panes, sets a preset, activates the pair, opens a group as tabs and runs Undo open through the registry
- **THEN** each step's workspace and store effects are observable through the core queries, with no desktop component involved

#### Scenario: Virtual route cannot become a pair side
- **WHEN** one pane shows a catalogue route with no durable folder target
- **THEN** Add both panes reports that pane as the reason it is unavailable, and execution saves nothing

### Requirement: Place actions reserve no global chords
This change SHALL add no default global key binding. Ctrl+Z SHALL remain global file-operation Undo, and Ctrl+D SHALL remain the favorites picker entry. Undo open SHALL be reachable from outcome feedback, the command palette and command discovery. Any picker-scoped hints for pair or group actions SHALL come from the shared scoped binding metadata. A user-assigned binding for a place action SHALL be keymap data subject to the existing conflict audit and SHALL be shown in Keyboard Help.

#### Scenario: Ctrl+Z still undoes files
- **WHEN** a group has been opened as tabs and the user presses Ctrl+Z in the workspace
- **THEN** global file Undo handles the key, and the group's tabs remain open
