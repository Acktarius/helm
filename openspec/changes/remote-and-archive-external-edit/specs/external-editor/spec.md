## MODIFIED Requirements

### Requirement: Non-local and directory targets are refused
Helm SHALL refuse external-editor open when `file.edit` targets a directory (without spawning) or when `to_os_path` returns Unsupported AND the target provider is read-only (such as `.7z`, `.rar`, or read-only remotes), failing with a typed unsupported error that includes an action hint (for example: copy the file out first). When `to_os_path` returns Unsupported on a **writable** regular file (such as SFTP or a writable `.zip`/`.tar`/`.tar.gz` archive), Helm SHALL open the file through a tracked `remote-edit-session` rather than refusing or leaving an untracked temp copy.

#### Scenario: Remote or archive path is unsupported
- **WHEN** `file.edit` targets a regular file on a read-only non-local provider (such as a `.7z` archive or read-only remote) whose provider does not support `to_os_path` or writes
- **THEN** the command fails with a typed unsupported error including an action hint and no process is spawned

#### Scenario: Writable remote or archive file opens via tracked edit session
- **WHEN** `file.edit` targets a regular file on a writable SFTP or `.zip` mount
- **THEN** Helm opens a tracked `EditSession` for that file and launches the resolved editor against its private temp path

#### Scenario: Directory is refused
- **WHEN** `file.edit` targets a directory with a local OS path
- **THEN** the command fails with a typed error and no process is spawned
