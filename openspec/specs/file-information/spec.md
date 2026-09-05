# file-information Specification

## Purpose
TBD - created by archiving change desktop-file-tools. Update Purpose after archive.
## Requirements
### Requirement: Explicit bounded file information
Helm SHALL provide Properties for the addressed file or selected set. Metadata work SHALL run on demand outside the workspace/listing lock, with bounded concurrency and result size. It SHALL report type, size where meaningful, available timestamps, permissions/read-only state, and symbolic link target where supported; unavailable fields and errors SHALL be explicit. It MUST NOT recursively scan directories, read file content, mutate permissions or follow links recursively.

#### Scenario: Slow metadata does not block navigation
- **WHEN** a Properties metadata probe is held pending
- **THEN** listing queries and navigation still complete and closing the dialog prevents stale results from reopening it

#### Scenario: Closing does not create unlimited blocked workers
- **WHEN** a file-information probe is stalled and the user repeatedly closes and starts new requests
- **THEN** the worker limit remains enforced until the stalled native call returns, without blocking navigation or waiting for that worker during closure

#### Scenario: Results are paged and bounded
- **WHEN** Properties inspects a large selected set
- **THEN** each query returns at most 256 rows, retained result data stays within its byte bound, and one failed file does not hide information available for other files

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

#### Scenario: Later selection changes do not redirect a launch
- **WHEN** Open With captures one selected set and the user later changes selection or navigates before choosing an application
- **THEN** the request token still addresses the original captured files and launches no file from the later selection
