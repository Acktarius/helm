## ADDED Requirements

### Requirement: Workspace can own bounded continuous discovery

Helm core SHALL offer an opt-in workspace lifecycle that repeatedly invokes the
existing bounded `DiscoveryProbe` browse without holding the workspace command
lock. It MUST keep at most 128 normalized candidates and 128 typed partial
errors, MUST replace the queryable snapshot atomically, MUST run at most one
continuous worker per workspace, and MUST stop the worker when the workspace is
dropped. Starting this lifecycle MUST NOT change the default one-shot behavior
of `helm-cli discover`.

#### Scenario: Late service replaces the cached snapshot
- **WHEN** an injected probe first returns no services and a later bounded browse returns one SFTP service
- **THEN** a later discovery query returns that candidate without an explicit `locations.discover` command

#### Scenario: Equal snapshots do not publish repeated changes
- **WHEN** consecutive browses normalize to the same candidates and errors
- **THEN** the cached generation stays unchanged and no additional locations-change event is emitted

#### Scenario: Changed snapshots are bounded and debounced
- **WHEN** rapid probe snapshots add, change, and remove candidates inside one debounce window
- **THEN** the cache never exceeds its caps and consumers receive one change invalidation for the newest generation

#### Scenario: Workspace shutdown stops browsing
- **WHEN** a workspace with continuous discovery is dropped
- **THEN** its worker is signalled, finishes at most its bounded in-flight browse, and performs no later browse

#### Scenario: One-shot CLI remains one-shot
- **WHEN** `helm-cli discover` runs without a continuous option
- **THEN** it invokes one bounded browse, prints that result, and exits
