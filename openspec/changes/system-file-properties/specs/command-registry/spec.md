## MODIFIED Requirements

### Requirement: File interchange and information commands are discoverable
The shared registry SHALL expose clipboard Copy/Cut/Paste, Copy Names, Properties and Open With actions with accurate titles. Desktop menus SHALL use live registry labels and bindings. File clipboard shortcuts SHALL yield to text-editing controls, and UI entry commands SHALL validate applicable core context before presenting a handoff. CLI clients SHALL be able to drive the underlying core export/import and information capabilities without needing a desktop dialog.

`file.properties` SHALL be documented and titled as opening the operating
system's Properties dialog, falling back to Helm's own bounded dialog when the
chosen set has no OS-accessible path or the system route is unavailable. A
failure of the system route SHALL be visible to the user — as the stated reason
accompanying the fallback — and MUST NOT be presented as an ordinary success.

#### Scenario: Commands match their available action
- **WHEN** the user inspects the command palette or file context menu
- **THEN** the new file actions are discoverable with their current key bindings and failures are shown rather than presented as success

#### Scenario: The Properties command describes what it actually opens
- **WHEN** the registry is enumerated
- **THEN** `file.properties` carries a title and description naming the system
  dialog and its fallback, rather than describing only Helm's own dialog
