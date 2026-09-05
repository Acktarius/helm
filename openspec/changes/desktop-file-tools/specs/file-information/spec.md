## ADDED Requirements

### Requirement: Explicit bounded file information
Helm SHALL provide Properties for the addressed file or selected set. Metadata work SHALL run on demand outside the workspace/listing lock, with bounded concurrency and result size. It SHALL report type, size where meaningful, available timestamps, permissions/read-only state, and symbolic link target where supported; unavailable fields and errors SHALL be explicit. It MUST NOT recursively scan directories, read file content, mutate permissions or follow links recursively.

#### Scenario: Slow metadata does not block navigation
- **WHEN** a Properties metadata probe is held pending
- **THEN** listing queries and navigation still complete and closing the dialog prevents stale results from reopening it

#### Scenario: Links and directories are inspected safely
- **WHEN** Properties opens for a symbolic link or directory
- **THEN** it displays the link's available target or directory metadata without recursive traversal

### Requirement: Exact text and application handoffs
Helm SHALL provide Copy Path, Copy Names, and Open With from discoverable commands and desktop context menus. Exports SHALL use a coherent core-owned selection-or-cursor snapshot and preserve exact names. Clipboard failures SHALL be visible. Open With SHALL use an explicit application choice and structured arguments, require an OS-accessible path, and reject unsupported provider handoffs with an action hint. The shared selection and metadata operations SHALL be exercisable from the CLI.

#### Scenario: Names with punctuation remain data
- **WHEN** selected files contain spaces, Unicode, quotes or shell metacharacters
- **THEN** copied names and launched arguments preserve the original values without shell interpretation

#### Scenario: Remote file has no OS path
- **WHEN** Open With is requested for a file whose provider cannot export an OS path
- **THEN** Helm reports that the file must first be copied locally and does not download or launch it
