# archive-provider Specification

## Purpose
TBD - created by archiving change phase-4-archives-as-directories. Update Purpose after archive.
## Requirements
### Requirement: Archive kind sniff from extension and magic
`helm-vfs` SHALL provide an archive sniffer that maps an extension allowlist (at least `.zip`, `.tar`, `.tar.gz`, `.tgz`) to a candidate kind and confirms the kind by reading magic bytes from a `VfsProvider` at a file path. Compound `.tar.gz` / `.tgz` SHALL be a single kind (not separate gzip-then-tar mounts).

#### Scenario: Zip magic confirms zip
- **WHEN** a path ends with `.zip` and the file starts with the ZIP local-file or EOCD magic
- **THEN** the sniffer reports zip

#### Scenario: Extension match with wrong magic fails
- **WHEN** a path ends with `.zip` but the content is not a zip
- **THEN** the sniffer returns a typed error and does not report a kind

#### Scenario: Tar gzip is one kind
- **WHEN** a path ends with `.tar.gz` or `.tgz` and the content is gzip-compressed tar
- **THEN** the sniffer reports a single tar-gzip kind

### Requirement: Zip and tar archive providers
`helm-vfs` SHALL provide `VfsProvider` implementations for zip and for tar/tar.gz that list members as a directory tree, stream member reads, and (for this capability) support write, mkdir, delete, and rename of members. `watch` SHALL be false. `atomic_publish` SHALL be true. Password-protected or unsupported format features SHALL return `VfsError::Unsupported` (or an equally typed refusal) without hanging or panicking.

#### Scenario: List and read a zip member
- **WHEN** a zip provider is opened over a fixture containing `photos/a.jpg`
- **THEN** listing the archive root and `photos/` yields those entries and reading `photos/a.jpg` returns the member bytes

#### Scenario: Zip members written with backslash separators nest
- **WHEN** a zip provider is opened over an archive whose member names use `\` separators (e.g. `docs\guide.md`, as PowerShell `Compress-Archive` writes them)
- **THEN** `\` is treated as `/`: the root lists a `docs` directory containing `guide.md`, implied parent directories are synthesized, and members named with `..` or a leading separator are not listed
- **AND** listed zip members carry a modification time: the extended-timestamp or NTFS extra field when present, otherwise the zone-less MS-DOS date/time read as UTC

#### Scenario: Watch is unsupported
- **WHEN** `watch` is called on an archive provider
- **THEN** the call returns `VfsError::Unsupported` and capabilities report `watch: false`

#### Scenario: Encrypted zip is refused
- **WHEN** the caller opens or reads a password-encrypted zip member without supported decryption
- **THEN** the provider returns a typed refusal and does not panic

### Requirement: Rewrite-on-commit publish for archive mutations
Archive providers SHALL honour the vfs-write atomic-publish contract by staging a replacement archive and atomically replacing the archive file on the **parent** provider only when the write (or other mutating op) completes successfully. An abandoned or failed mutation MUST leave the original archive bytes unchanged and MUST NOT leave a partial archive observable at the archive file’s final name.

#### Scenario: Failed member write leaves original archive intact
- **WHEN** a write of a new member is abandoned or fails before publish
- **THEN** reading the archive file on the parent still yields the original archive content

#### Scenario: Successful mkdir is visible after publish
- **WHEN** `mkdir` completes inside an archive
- **THEN** a subsequent list through the archive provider shows the new directory and the parent archive file has been replaced atomically

### Requirement: Dynamic path-keyed archive mounts
A shared mount table used by the workspace and the operation engine SHALL support mounting an archive provider at the archive file’s absolute `VPath` and unmounting that prefix when no longer needed. Resolution SHALL continue to use longest whole-segment prefix so paths under the archive file resolve to the archive provider.

#### Scenario: Mount then resolve member path
- **WHEN** an archive is mounted at `/data/backup.zip` and `/data/backup.zip/photos/a.jpg` is resolved
- **THEN** the archive provider is selected with a relative path for `photos/a.jpg`

#### Scenario: Nested archive mount
- **WHEN** an inner archive file inside an outer archive is mounted at its absolute `VPath`
- **THEN** paths under the inner mount resolve to the inner provider without disturbing the outer mount

### Requirement: Trash inside an archive deletes the member
Deleting or trashing a path whose resolved provider is an archive provider SHALL remove the archive member (permanent delete of that member) rather than invoking OS trash via `to_os_path`.

#### Scenario: Delete member does not require OS path
- **WHEN** `delete` runs on a path inside a mounted archive
- **THEN** the member is removed from the archive on successful publish and `to_os_path` is not required for success

### Requirement: Malformed archives never panic
Parsing or listing a truncated, hostile, or corrupted archive MUST return a typed `VfsError` and MUST NOT panic. A fuzz corpus and `cargo-fuzz` targets for zip and tar parsing SHALL exist so continuous fuzzing can exercise this obligation.

#### Scenario: Truncated zip list fails typed
- **WHEN** `list` is invoked on a truncated zip fixture
- **THEN** the call returns a typed error and the process remains alive

### Requirement: SevenZ read-only archive provider
`helm-vfs` SHALL provide a `VfsProvider` for 7z archives that lists members as a directory tree and streams member reads. `write`, `mkdir`, `delete`, and `rename` SHALL return `VfsError::Unsupported`. `watch` SHALL be false. Password-protected or unsupported 7z features SHALL return a typed refusal without panicking.

#### Scenario: List and read a 7z member
- **WHEN** a 7z provider is opened over a fixture containing `docs/readme.txt`
- **THEN** listing the archive root and `docs/` yields those entries and reading `docs/readme.txt` returns the member bytes

#### Scenario: Write into 7z is unsupported
- **WHEN** `write` is called on a path inside a 7z provider
- **THEN** the call returns `VfsError::Unsupported`

### Requirement: Rar read-only provider behind unrar feature
When the `unrar` Cargo feature of `helm-vfs` is enabled, `helm-vfs` SHALL provide a read-only rar archive provider with the same capability shape as 7z (list/read only; mutations Unsupported; watch false). The `unrar` feature SHALL default to **off**. When the feature is off, `.rar` MUST NOT be treated as an enterable archive allowlist hit (sniff/enter refuse with a typed error).

#### Scenario: Feature off refuses rar enter allowlist
- **WHEN** the default build (no `unrar` feature) considers a path ending in `.rar`
- **THEN** the path is not an allowlisted enterable archive (or sniff/enter returns a typed refusal)

#### Scenario: Feature on lists a rar member
- **WHEN** built with `unrar` and a rar provider is opened over a fixture with a readable member
- **THEN** listing and reading that member succeeds without panic

### Requirement: Sniffer recognizes 7z and feature-gated rar
The archive sniffer SHALL map `.7z` (with confirming magic) to a sevenz kind. When the `unrar` feature is enabled, it SHALL map `.rar` (with confirming magic) to a rar kind. Wrong magic MUST yield a typed error without reporting a kind.

#### Scenario: 7z magic confirms
- **WHEN** a path ends with `.7z` and content matches 7z magic
- **THEN** the sniffer reports sevenz

#### Scenario: Wrong 7z magic fails
- **WHEN** a path ends with `.7z` but content is not 7z
- **THEN** the sniffer returns a typed error and does not report a kind

