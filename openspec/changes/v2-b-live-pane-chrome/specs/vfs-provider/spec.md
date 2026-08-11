## ADDED Requirements

### Requirement: Provider identity resolves with the serving mount
`helm_vfs::ProviderKind` SHALL be `#[non_exhaustive]` with `Unknown`, `Local`, `Sftp`, `Archive`, and `Virtual`. `VfsProvider::kind()` SHALL have a source-compatible `Unknown` default; production Local/SFTP/archive providers and Fake SHALL override it, with Fake reporting `Virtual`. MountTable SHALL resolve kind with the same longest segment-prefix rule used to resolve the serving provider.

#### Scenario: Longest mount determines provider kind
- **WHEN** overlapping mounts cover a logical path
- **THEN** provider identity comes from the longest matching mount rather than registration order or frontend path inspection

#### Scenario: Unclassified provider remains representable
- **WHEN** a provider does not override the default identity method
- **THEN** its kind is `Unknown`, while Fake explicitly reports `Virtual`
