## ADDED Requirements

### Requirement: The testkit seeds fake trash inventories
`helm-testkit` SHALL provide a `TrashFixture` that builds `FakeTrash` inventories from a builder or a TOML fixture. A fixture SHALL be able to contain:
- items with or without an original location and a deletion time;
- items "deleted by another app", which have no receipt;
- twins that share an original path;
- orphaned payloads and malformed records;
- per-source states: complete, partial, timed out, unreadable, not checked;
- injected restore and purge refusals, collisions and `CrossVolume`.

Fixture names and original paths SHALL be able to use the hostile-filename set. A stress generator SHALL produce at least 150,000 items deterministically. Every fixture SHALL behave identically on every host OS.

#### Scenario: Hostile names survive a restore round trip
- **WHEN** a fixture item with a non-UTF-8 name is listed and restored through core against FakeTrash and FakeVfs
- **THEN** the exact native name is restored, and the display text of a lossy alias never selects a different item

#### Scenario: Stress fixture is deterministic
- **WHEN** the stress generator is run twice with the same seed
- **THEN** both inventories have identical keys, order and deletion times
