## ADDED Requirements

### Requirement: Command registry snapshot gate enforces the keymap contract
CI SHALL enforce a committed snapshot of the command registry covering command ids, their argument schemas, and their default key bindings. A change to any of those MUST fail CI until the snapshot is deliberately updated in the same change. This makes the Total Commander compatibility contract mechanically enforced rather than prose, and a deliberate snapshot update is the point at which a keymap deviation must be documented.

#### Scenario: Removing a command fails CI
- **WHEN** a registered command id is removed without updating the snapshot
- **THEN** the snapshot test fails

#### Scenario: Changing a default binding fails CI
- **WHEN** a default key binding is changed without updating the snapshot
- **THEN** the snapshot test fails

#### Scenario: Deliberate update passes
- **WHEN** the registry changes and the snapshot is updated in the same change
- **THEN** CI passes

### Requirement: helm-platform coverage floor applies to real code
The existing `helm-platform` coverage floor SHALL be met by the drive-enumeration code introduced in this change, rather than by an error-variant display test alone.

#### Scenario: Coverage gate holds with new platform code
- **WHEN** coverage runs after drive enumeration lands in `helm-platform`
- **THEN** the crate meets its configured coverage floor
