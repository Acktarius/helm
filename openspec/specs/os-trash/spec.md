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

### Requirement: Permanent delete requires explicit confirmation while configured

`file.delete_permanent` SHALL accept a confirmation argument defaulting to
unconfirmed. While the confirm-permanent-delete setting is on — which it is by
default — an unconfirmed call SHALL be refused with a typed
`ConfirmationRequired` error naming what would have been deleted, and nothing
SHALL be deleted. A call carrying explicit confirmation SHALL proceed. With
the setting off, an unconfirmed call SHALL proceed as it did before this
change.

The policy lives in core rather than in each frontend so that one guarantee
has one implementation and stays drivable headless; a confirmation that exists
only in a GUI dialog is not a guarantee the CLI or the TUI can honour.

#### Scenario: Unconfirmed permanent delete is refused by default

- **WHEN** `file.delete_permanent` is dispatched without confirmation and the
  setting is at its default
- **THEN** a typed confirmation-required error naming the target is returned
  and the target still exists

#### Scenario: Confirmed permanent delete proceeds

- **WHEN** `file.delete_permanent` is dispatched carrying explicit
  confirmation
- **THEN** the target is permanently deleted through the same queued job path
  as before

#### Scenario: Disabling the setting restores unprompted deletion

- **WHEN** the confirm-permanent-delete setting is off and
  `file.delete_permanent` is dispatched without confirmation
- **THEN** the target is permanently deleted without a refusal

#### Scenario: Trash confirmation is governed separately

- **WHEN** `file.trash` is dispatched with the confirm-permanent-delete
  setting on but the confirm-trash setting off, over targets that all resolve
  an OS path
- **THEN** it proceeds without requiring confirmation — trash answers to its
  own setting, not this one

#### Scenario: The CLI can confirm

- **WHEN** `helm-cli` is asked to permanently delete a fixture path with its
  confirmation flag
- **THEN** the path is deleted; without the flag it reports the typed
  confirmation-required refusal and deletes nothing

### Requirement: Trash requires confirmation while configured, and always over the permanent fallback

`file.trash` SHALL accept a confirmation argument defaulting to unconfirmed.
While the confirm-trash setting is on — which it is by default — an
unconfirmed call SHALL be refused with the typed `ConfirmationRequired` error
naming what would be trashed, and nothing SHALL be submitted. A call carrying
explicit confirmation SHALL proceed. With the setting off, an unconfirmed call
whose every chosen target can resolve an OS path SHALL proceed as before.

Independently of the setting, when any chosen target's provider reports
`to_os_path` as `Unsupported` — the targets ADR-0029 sends to permanent
`VfsProvider::delete` — an unconfirmed call SHALL be refused, and the
refusal's reason SHALL state that those targets cannot go to the OS trash and
would be permanently deleted, naming them. Turning the confirm-trash setting
off SHALL NOT disable this refusal.

The policy lives in core, like the permanent-delete confirmation: one
guarantee, one implementation, honoured by every frontend.

#### Scenario: Unconfirmed trash is refused by default

- **WHEN** `file.trash` is dispatched without confirmation and the
  confirm-trash setting is at its default
- **THEN** a typed confirmation-required error naming the target is returned
  and the target still exists

#### Scenario: Confirmed trash proceeds

- **WHEN** `file.trash` is dispatched carrying explicit confirmation
- **THEN** the target is trashed through the same queued job path as before

#### Scenario: Disabling the setting restores unprompted trash for OS paths

- **WHEN** the confirm-trash setting is off and `file.trash` is dispatched
  without confirmation over targets that all resolve an OS path
- **THEN** the trash job is submitted without a refusal

#### Scenario: The permanent fallback confirms even with the setting off

- **WHEN** the confirm-trash setting is off and `file.trash` is dispatched
  without confirmation over a target whose provider reports `to_os_path` as
  `Unsupported`
- **THEN** a typed confirmation-required error is returned whose reason names
  that target as one that would be permanently deleted, and the target still
  exists

#### Scenario: A confirmed fallback trash still deletes via the provider

- **WHEN** `file.trash` is dispatched carrying explicit confirmation over such
  a target
- **THEN** the item completes through `VfsProvider::delete` exactly as the
  trash job specifies (ADR-0029)

### Requirement: Trash reports exact restore capability
The portable trash port SHALL return either a versioned exact restore receipt
or a successful-but-not-restorable reason for each moved item. A receipt SHALL
identify the platform trash item and original path without relying on filename
recency. OS-specific receipt representation MUST remain inside
`helm-platform`.

#### Scenario: Restorable trash returns identity
- **WHEN** the platform can enumerate and restore the exact item it moved
- **THEN** trash success includes a receipt that resolves back to that item after restart

#### Scenario: Platform limitation does not fake identity
- **WHEN** the platform moves an item to trash but cannot identify it for programmatic restore
- **THEN** trash succeeds with a non-restorable reason and no guessed receipt

### Requirement: Restore refuses collisions and twins
The trash port SHALL restore only the item named by its receipt and SHALL
refuse when the original path is occupied, the receipt is missing/stale, or
multiple trash items cannot be distinguished. Refusal MUST leave the
occupying path untouched.

#### Scenario: Occupied original path blocks restore
- **WHEN** a new file exists at a receipt's original path
- **THEN** restore returns a typed collision and neither the new file nor the trash item is removed

### Requirement: Captured destructive commands resolve atomically
`file.trash` and `file.delete_permanent` SHALL accept an optional plain `capture` scope while preserving existing confirmation settings, permanent-fallback classification and operation engine. Core SHALL validate pane/tab/source and selection ownership, and check directory generation, source and epoch and resolve the entire chosen set under ONE listing-table lock. It MUST NOT drop missing selected rows, consult a fresh cursor fallback, restore old marks or resolve a recycled slot after capture changes. Typed refusal SHALL enqueue no destructive job. Captured fed-Find commands SHALL address exactly the stable full-path hit from the same session and cursor and refuse changed or missing hit/session/overlay ownership without falling through to directory marks.

This pins operation request creation to observed listing ownership. It does not pin physical filesystem objects against later external path replacement after enqueueing. Strict refusal on any directory listing generation change is permitted; explicit cancellation and reopening captures fresh state.

Captured directory resolution SHALL copy native basenames under that same table lock and construct native targets internally; lossy display text MUST NOT select a distinct replacement-character alias. Native name arrays SHALL NOT cross the API boundary.

#### Scenario: A late watch replacement cannot retarget confirmation
- **WHEN** a real incremental watch deletes a chosen entry and recycles its slot immediately before confirmed row resolution, leaving the enumeration epoch unchanged
- **THEN** the captured command checks the changed generation inside the same table lock and refuses without enqueueing or deleting the replacement

#### Scenario: A deletion cannot reduce or redirect the chosen set
- **WHEN** a captured selected row disappears without replacement
- **THEN** confirmation refuses the whole operation instead of deleting only remaining marks or a fresh cursor fallback

#### Scenario: Fed Find acts on its visible full-path hit
- **WHEN** a fed pane has unrelated underlying directory marks and a captured hit is confirmed
- **THEN** Trash/delete acts on that exact hit and preserves unrelated directory marks; changed hit/session/overlay ownership refuses with all surviving files intact

#### Scenario: Legacy confirmation remains compatible
- **WHEN** null, empty or confirmed-only arguments omit capture
- **THEN** historical current-selection targeting and the existing confirmation/permanent-subset policy remain unchanged

#### Scenario: Native display aliases cannot retarget captured operations
- **WHEN** the chosen native name and a distinct valid-UTF name share the same lossy display
- **THEN** captured Trash/delete removes only the exact native chosen path and preserves the alias and unrelated bytes

### Requirement: Windows can ask for consent to recycle protected items

Helm SHALL allow the Windows shell to request elevation for a Recycle Bin operation that requires it. Each selected item SHALL have its own outcome. Declining consent SHALL leave the affected item in place without an automatic retry or a suggestion to delete it permanently.

#### Scenario: Approve the shell prompt

- **WHEN** a user approves elevation to recycle a protected file on a supported volume
- **THEN** Windows moves the file into the Recycle Bin and Helm reports success for that file

#### Scenario: Decline the shell prompt

- **WHEN** a user declines elevation
- **THEN** the affected item remains in place and the job records a refusal
