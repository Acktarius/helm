## ADDED Requirements

### Requirement: FakeVfs models link nodes and link refusals
`FakeVfs` SHALL implement `create_link` and `remove_link_guarded` in memory for all three kinds. It SHALL hold symbolic links and junctions as link nodes with stored target text and node identity. Hard links SHALL be extra names for one node with a link count. Builders SHALL be able to switch off each kind's capability flag, and to assign items to separate volumes so cross-volume hard links fail with `CrossDevice`. The single fault-injection hook SHALL be able to make a link call fail with `PrivilegeRequired`, `Unsupported` or a generic I/O error. Link calls SHALL be counted separately so tests can assert that listing and the `LinkOptions` query create nothing.

#### Scenario: Injected privilege refusal reaches the job
- **WHEN** a FakeVfs fault makes symbolic-link creation fail with `PrivilegeRequired` and a create-link job runs
- **THEN** the item fails with that typed reason and no link node exists

#### Scenario: Hard link names share one node
- **WHEN** a hard link is created in FakeVfs and the original name is then deleted
- **THEN** the content stays readable through the link and the node's link count is one
