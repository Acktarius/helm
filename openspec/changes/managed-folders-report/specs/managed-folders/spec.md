## ADDED Requirements

### Requirement: Users enroll managed roots

Helm SHALL manage only folders under roots the user has configured. Built-in defaults SHALL enroll no root. Each root SHALL have a stable id and a mode, `observe` or `allocate`. Roots SHALL NOT overlap and SHALL NOT be a volume root. A root id without a path on the current machine SHALL be dormant.

#### Scenario: Nothing is managed by default

- **WHEN** Helm runs with no managed-folders configuration
- **THEN** the report lists no roots and no folders

#### Scenario: Overlapping roots

- **WHEN** one configured root lies inside another
- **THEN** the configuration is rejected with a message naming both roots, and nothing is reported

#### Scenario: Dormant root

- **WHEN** `managed.toml` names a root that `managed.local.toml` does not map on this machine
- **THEN** the report shows the root as dormant and the configuration is otherwise used

### Requirement: Kinds define lifetimes

Helm SHALL provide the kinds `tmp`, `scratch`, `worktree`, `evidence` and `cache` with default retention, and SHALL accept user-defined kinds. The `cache` kind SHALL have no age-based expiry.

#### Scenario: Custom kind

- **WHEN** the user defines a kind `bench` with 3 days retention and creates a folder of that kind
- **THEN** the report shows the folder with a retention ending 3 days after creation

### Requirement: Configuration fails fast

Managed-folders configuration files SHALL carry a version, and Helm SHALL reject unknown keys and malformed input before any report or action, naming the file and the problem.

#### Scenario: Unknown key

- **WHEN** `managed.toml` contains an unknown key
- **THEN** Helm reports the file and key and performs no managed-folders work

### Requirement: Report explains every folder

Helm SHALL report every direct child of each active root with its size or pending size, kind, age, retention, producer, pin state and the reasons for its state. The report SHALL be available as JSON through `helm-cli` and SHALL NOT modify anything.

#### Scenario: Size still pending

- **WHEN** a folder's size scan has not finished
- **THEN** the report shows its size as pending, not as zero

### Requirement: Folders are created with a lease

`helm-cli managed new` SHALL create a folder in an allocate root, write its lease and print its absolute path.

#### Scenario: New scratch folder

- **WHEN** the user runs `managed new scratch --why "parser repro"`
- **THEN** a new folder exists in the allocate root with a lease of kind `scratch` and that reason, and its path is printed

### Requirement: Pins and adoption are explicit

The user SHALL be able to pin and unpin a managed folder. Existing folders SHALL receive a lease only through an explicit adopt with a chosen kind; Helm SHALL NOT assign retention to a folder without a lease.

#### Scenario: Folder without a lease

- **WHEN** a root contains a folder with no lease
- **THEN** the report shows it as unclassified with no retention

#### Scenario: Pin

- **WHEN** the user pins a folder
- **THEN** the report shows it pinned with no retention end
