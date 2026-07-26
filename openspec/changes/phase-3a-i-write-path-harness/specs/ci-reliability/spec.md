## ADDED Requirements

### Requirement: The write conformance suite runs on every supported OS
CI SHALL execute the shared write-side conformance suite against every provider on Linux, Windows and macOS. Write semantics are where the platforms genuinely diverge — case-insensitivity, rename over an existing destination, reserved names, path length — so a suite that runs only on Linux would certify behaviour it never observed.

#### Scenario: A platform divergence fails CI
- **WHEN** a provider's behaviour differs from the contract on one OS
- **THEN** that OS's job fails, rather than the divergence surfacing later as data loss

#### Scenario: Both providers are covered on each OS
- **WHEN** the matrix runs
- **THEN** the suite executes against the in-memory provider and the real-filesystem provider on each OS

### Requirement: Hostile-name write coverage joins the real-filesystem matrix
The existing real-filesystem hostile-name job SHALL additionally exercise **creating** those names, not only listing them. Creation is the operation that reveals a name the platform silently normalises, refuses, or maps onto an existing entry.

#### Scenario: A name that cannot be created is a recorded expectation
- **WHEN** the hostile-name suite creates fixture names on an OS
- **THEN** each name either round-trips exactly or is refused in a way the fixture's per-OS applicability flags predict — never silently altered

### Requirement: Real-filesystem tests are confined and self-cleaning
Every test touching a real filesystem SHALL work inside a temporary directory and remove it afterwards. No test may write outside one, and none may depend on state left by another.

This change is the first to write to real filesystems at all; a test that escapes its temporary directory on a developer's machine is a far worse failure than a red build.

#### Scenario: No test writes outside its temporary directory
- **WHEN** the real-filesystem suite runs
- **THEN** every path it creates is beneath a temporary directory it owns, and that directory is gone afterwards
