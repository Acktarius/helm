## ADDED Requirements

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

#### Scenario: Trash is unaffected

- **WHEN** `file.trash` is dispatched with the confirm setting on
- **THEN** it proceeds without requiring confirmation, because trash is
  recoverable

#### Scenario: The CLI can confirm

- **WHEN** `helm-cli` is asked to permanently delete a fixture path with its
  confirmation flag
- **THEN** the path is deleted; without the flag it reports the typed
  confirmation-required refusal and deletes nothing
