# os-trash delta — confirm-trash-delete

## ADDED Requirements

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

## MODIFIED Requirements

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
