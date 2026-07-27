## MODIFIED Requirements

### Requirement: Full VfsProvider method set
`VfsProvider` SHALL declare the ARCHITECTURE §5.2 method set (`list`, `metadata`, `read`, `write`, `mkdir`, `delete`, `rename`, `watch`, `capabilities`). The trait SHALL remain synchronous and object-safe; `DirEntry.name` SHALL be a `VfsName`.

The write-side methods SHALL carry **normative semantics** on the trait — atomic publish, overwrite behaviour, and error taxonomy — rather than existing only as signatures that default to `Unsupported`. Two providers implementing the same signature to different semantics is indistinguishable from a correct implementation until it corrupts data, so the contract lives with the declaration and is verified by the shared conformance suite (see the `vfs-write` capability).

`Capabilities` flags SHALL be obligations rather than hints: a flag reported true means the operation is implemented and honours the documented contract.

#### Scenario: Unsupported ops are typed errors
- **WHEN** a caller invokes a method the provider does not implement
- **THEN** the call returns `VfsError::Unsupported { op }` and MUST NOT panic

#### Scenario: A true capability flag implies contract compliance
- **WHEN** a provider reports a write-side capability as true
- **THEN** that operation passes the shared conformance suite for that provider

#### Scenario: Write-side semantics are documented with the trait
- **WHEN** an implementer reads the trait
- **THEN** each write-side method states its atomicity, its behaviour when the target exists, and which typed errors it returns — sufficient to implement a new provider without reading an existing one
