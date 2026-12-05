## MODIFIED Requirements

### Requirement: Metadata carries file type and hidden flag
`Metadata` SHALL expose a `FileType` distinguishing `File`, `Dir`, and `Symlink` (with optional target kind, representing broken links), plus `size`, `mtime`, and `is_hidden`. `Metadata` SHALL also expose `attributes` with three tri-state flags, `readonly`, `system` and `executable`, each known-true, known-false or unknown. A provider SHALL fill an attribute only from data its listing or metadata call already obtained: the Windows directory record's attribute bits (read-only, system), the Unix mode from the `lstat` the local provider already performs (read-only when no write bit is set; executable for files with any execute bit), and SFTP permissions when the server returns them. A provider MUST NOT add a system call, request or file open to learn an attribute. Attributes a provider cannot learn this way SHALL be unknown.

#### Scenario: Symlink type representable
- **WHEN** a provider yields a symlink entry whose target is missing
- **THEN** the metadata's file type is `Symlink` with no target kind

#### Scenario: Windows attributes come from the directory record
- **WHEN** the local provider lists a Windows directory containing a read-only file and a system file
- **THEN** their metadata reports `readonly` and `system` as known-true, `executable` as unknown, and no per-entry call is added to the listing

#### Scenario: Unix mode fills read-only and executable
- **WHEN** the local provider lists a Unix directory containing a file with mode `0o555` and a file with mode `0o644`
- **THEN** the first reports `readonly` true and `executable` true, the second reports both false, and `system` is unknown for both

#### Scenario: Unknown where the provider cannot tell
- **WHEN** an archive provider lists entries
- **THEN** every attribute flag is unknown
