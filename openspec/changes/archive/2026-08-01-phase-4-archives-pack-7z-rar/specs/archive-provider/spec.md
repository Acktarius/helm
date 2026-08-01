## ADDED Requirements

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
