## ADDED Requirements

### Requirement: The picker shows dynamic favorites and their resolved paths
The Favorites & folders picker SHALL show a dynamic favorite with its label, its canonical template (tokens visually distinct from literal text) and an accessible "Dynamic" marker, without resolving it while opening or searching. For the highlighted no-I/O favorite, the detail area SHALL show the resolved path from a no-I/O resolve request. For a file-system favorite, the detail SHALL offer Show target, a keyboard and pointer action, and SHALL show the resolved path only after it is used. Pending, slow and stalled resolution SHALL show a cancellable state. Moving the selection or closing the picker SHALL cancel it. Enter SHALL send the displayed resolved destination as the expected destination. On resolution changed, the picker SHALL update the detail, keep the selection, and require another activation. Typed errors SHALL appear in the detail with cause-specific actions: Edit favorite for template and variable errors, Create folder… for creatable missing folders, and Retry after cancellation. The pane and query SHALL be preserved. Copy path SHALL copy the resolved path when one is displayed and SHALL otherwise be labeled Copy template.

#### Scenario: Date favorite shows where it goes
- **WHEN** the user highlights a `{documents}/Reports/{yyyy}/{mm}` favorite
- **THEN** the detail shows the concrete resolved path before Enter, and Enter opens exactly that folder

#### Scenario: Newest-child favorite waits for Show target
- **WHEN** the picker opens with a `{newest:release-*}` favorite as the first result
- **THEN** no listing starts, the detail offers Show target, and using Show target displays the chosen folder

#### Scenario: Error keeps the picker usable
- **WHEN** Enter on a dynamic favorite returns undefined variable
- **THEN** the detail names the variable with Edit favorite, the query and selection are kept and the pane is unchanged

### Requirement: Missing templated folders use the New folder confirmation
Create folder… on a creatable missing-folder result SHALL open the normal New folder prompt in a create-missing form. The form SHALL show the full path, the existing parent, and each folder to be created. Confirming SHALL dispatch the confirmed create-missing-folder command. Cancelling SHALL create nothing. Progress, failures and Undo SHALL appear through the normal operation surfaces. The captured pane SHALL open the created folder only after the final segment succeeds. Non-creatable results SHALL NOT offer Create folder….

#### Scenario: Confirm creates and opens
- **WHEN** the user confirms Create folder for missing `2027/01`
- **THEN** both folders appear through normal New folder operations and the captured pane opens the new folder

#### Scenario: Cancel creates nothing
- **WHEN** the user cancels the create-missing prompt
- **THEN** no folder is created and the picker returns to the missing-folder detail

### Requirement: The favorites manager edits dynamic targets
The favorites manager SHALL offer a Folder or Dynamic target type for local and saved-connection targets. The Dynamic type SHALL provide token help listing the exact token set and placement rules. It SHALL show the native-variable conversion with an explicit keep-literal choice and a live preview for no-I/O drafts. It SHALL offer Show target for file-system drafts and show typed validation errors at their position in the template. It SHALL warn, without blocking Save, when a variable is undefined on this machine. For remote targets it SHALL reject local-only tokens. Saving SHALL follow the manager's explicit Save/Cancel and draft protection.

#### Scenario: Native variable conversion is visible
- **WHEN** the user types `%USERPROFILE%\Projects` in a Dynamic target on Windows
- **THEN** the editor shows `{env:USERPROFILE}\Projects` and its preview before Save, with a keep-literal choice

#### Scenario: Invalid token is shown at its position
- **WHEN** the user types `{YYYY}`
- **THEN** Save is unavailable and the field marks that token with the suggestion `{yyyy}`
