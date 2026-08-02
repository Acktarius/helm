# os-trash Specification

## Purpose
Move selected paths into the OS trash / recycle facility through a
`helm-platform` port and a thin queued engine job (`file.trash`, F8/Delete,
`helm-cli trash`). Permanent delete stays on `VfsProvider::delete` /
Shift+Delete; trash refusal never falls through to permanent removal.
## Requirements
### Requirement: The platform can move paths into the OS trash
`helm-platform` SHALL expose a portable trash port that moves a filesystem path into the operating system's trash or recycle facility. Implementations SHALL exist for the supported desktop OSes Helm ships, and tests SHALL be able to inject a fake that records moves without touching a real recycle bin.

The port MUST NOT permanently delete the path. Callers that need permanent removal use `VfsProvider::delete`.

#### Scenario: A successful trash removes the path from its original location
- **WHEN** trash is asked to move an existing file path it supports
- **THEN** the path is no longer present at the original location and the call succeeds

#### Scenario: A fake trash is recoverable in tests
- **WHEN** a test injects FakeTrash, trashes a path, then asks the fake to restore it
- **THEN** the path is present again at the original location

#### Scenario: Unsupported or refused trash fails without deleting
- **WHEN** the platform cannot trash a path (unsupported volume, missing API, permission)
- **THEN** the call returns a typed error and the path remains at its original location

### Requirement: Trash is a thin queued job
The operation engine SHALL accept a trash job request naming one or more targets. It SHALL plan one item per target and attempt to resolve each to an OS path for the platform trash port.

When `to_os_path` succeeds, trash execution MUST invoke the platform trash port and MUST NOT call `VfsProvider::delete`. If the platform then refuses, the item fails and the path MUST remain — no fall-through to permanent delete (ADR-0025).

When `to_os_path` returns `VfsError::Unsupported`, trash execution MAY call `VfsProvider::delete` to remove the entry (ADR-0029) — required for archive members and other non-OS paths so F8 is not a dead chord. That path is not OS-recoverable trash.

Trash jobs SHALL appear in the ordinary job queries and MAY be paused or cancelled between items. Item failures SHALL be recorded.

#### Scenario: A trash job settles after moving every target
- **WHEN** a trash job over two supported files runs to completion against FakeTrash
- **THEN** both paths are gone from their originals, the job completes cleanly, and FakeTrash recorded both moves

#### Scenario: A refused target does not permanently delete
- **WHEN** a trash job includes a path whose OS path resolved and the platform then refuses
- **THEN** that item is recorded as a failure, the path still exists, and no `VfsProvider::delete` ran for it

#### Scenario: Unsupported OS path deletes via the provider
- **WHEN** a trash job targets a path whose provider reports `to_os_path` as Unsupported (for example a mounted archive member)
- **THEN** the item completes by removing the entry through `VfsProvider::delete` without requiring FakeTrash or OS trash

#### Scenario: Trash is observable on the job surface
- **WHEN** a trash job is submitted
- **THEN** `Query::Jobs` lists it with a trash verb and progress in items

### Requirement: Recoverable delete is a registered command and default binding
The command registry SHALL contain `file.trash` for moving the current selection to the OS trash. The default keymap SHALL bind `F8` and `Delete` to that command. `file.delete_permanent` SHALL remain bound only to `Shift+Delete`.

#### Scenario: F8 and Delete dispatch trash
- **WHEN** `F8` or `Delete` is resolved against the default map
- **THEN** both resolve to `file.trash`

#### Scenario: Permanent delete stays Shift+Delete-only
- **WHEN** the default map is enumerated for `file.delete_permanent`
- **THEN** its only binding is `Shift+Delete`

#### Scenario: The palette offers trash distinctly from permanent delete
- **WHEN** the registry is enumerated
- **THEN** it includes `file.trash` with a title that does not claim the deletion is permanent, and `file.delete_permanent` still names permanence

### Requirement: The CLI can trash through the same job path
`helm-cli` SHALL provide a `trash` subcommand that submits a trash job against a queue directory and waits for settlement when requested, using the same engine path as desktop `file.trash`.

#### Scenario: CLI trash removes a fixture file via FakeTrash or platform
- **WHEN** `helm-cli trash` is run against a writable fixture with an attached engine
- **THEN** the named path leaves its original location through the trash job, not through permanent delete

