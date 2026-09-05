## MODIFIED Requirements

### Requirement: file.copy_path is a registered command

The command registry SHALL contain `file.copy_path`, which resolves the active chosen set (selection, otherwise cursor) so a frontend can place exact paths on the clipboard. The `vanilla-tc` preset SHALL retain its Ctrl+P binding. The command SHALL be bindable and palette-searchable and refuse an absent or stale chosen set. Path text SHALL cross the shared core API from a coherent snapshot rather than being reconstructed in the frontend. Native clipboard writes and errors belong to the platform/shell handoff.

The existing cursor-path query SHALL remain available for callers that explicitly request only the cursor. Its absence result SHALL remain distinguishable from an empty path.

#### Scenario: The command is registered and enumerable
- **WHEN** the registry is enumerated
- **THEN** it includes `file.copy_path` with a title naming the copy-path behavior

#### Scenario: The cursor entry's path is readable as text
- **WHEN** a pane's cursor rests on an entry and that pane's cursor path is queried
- **THEN** the entry's full path is reported as text

#### Scenario: Dispatching it with a cursor entry succeeds
- **WHEN** `file.copy_path` is dispatched with no selection and a cursor resting on an entry
- **THEN** the command succeeds and the coherent export contains that exact path

#### Scenario: Selection takes precedence
- **WHEN** `file.copy_path` is invoked with selected entries
- **THEN** the export contains exactly the selected paths rather than only the cursor path

#### Scenario: An empty pane is refused, not guessed
- **WHEN** `file.copy_path` is dispatched with no selection or cursor entry available
- **THEN** a typed error is returned and no path is produced

#### Scenario: The query reports absence rather than an empty string
- **WHEN** a pane with no cursor entry has its cursor path queried
- **THEN** the result distinguishes no entry from a path rather than reporting a placeholder path

## ADDED Requirements

### Requirement: File interchange and information commands are discoverable
The shared registry SHALL expose clipboard Copy/Cut/Paste, Copy Names, Properties and Open With actions with accurate titles. Desktop menus SHALL use live registry labels and bindings. File clipboard shortcuts SHALL yield to text-editing controls, and UI entry commands SHALL validate applicable core context before presenting a handoff. CLI clients SHALL be able to drive the underlying core export/import and information capabilities without needing a desktop dialog.

#### Scenario: Commands match their available action
- **WHEN** the user inspects the command palette or file context menu
- **THEN** the new file actions are discoverable with their current key bindings and failures are shown rather than presented as success
