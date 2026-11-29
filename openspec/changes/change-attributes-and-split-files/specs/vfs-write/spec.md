## ADDED Requirements

### Requirement: Providers declare and implement optional attribute mutation
`VfsCapabilities` SHALL declare supported attribute mutations (`set_mtime`, `set_windows_attrs`, `set_posix_mode`), and `VfsProvider::set_attributes` SHALL default to returning `VfsError::Unsupported`. `LocalProvider` SHALL implement platform-appropriate timestamp and flag/mode updates; `SftpProvider` SHALL implement `mtime` and POSIX mode updates; archive providers SHALL return `VfsError::Unsupported`.

#### Scenario: LocalProvider sets modification time and platform flags
- **WHEN** `LocalProvider::set_attributes` updates `mtime` on a local file
- **THEN** a subsequent `stat` returns the updated modification time
