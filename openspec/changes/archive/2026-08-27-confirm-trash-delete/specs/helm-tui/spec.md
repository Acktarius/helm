# helm-tui delta — confirm-trash-delete

## ADDED Requirements

### Requirement: Trash asks for confirmation in-app

An unconfirmed `file.trash` refused by core with `ConfirmationRequired` SHALL
park behind the same y/n prompt shape as permanent delete, naming the target
and showing the refusal's core-produced reason (which distinguishes trash
from the permanent fallback). `y` SHALL re-issue `file.trash` with
`{"confirmed": true}`; `n`/`Esc` SHALL cancel with nothing trashed. No chord
SHALL ever carry `{"confirmed": true}` for `file.trash` either.

#### Scenario: F8 prompts, y trashes

- **WHEN** F8 is pressed at the shipped default (`confirm_trash = true`) and
  the user answers `y`
- **THEN** the cursor target leaves its location via a confirmed re-dispatch
  of `file.trash`

#### Scenario: F8 prompts, n cancels

- **WHEN** F8 is pressed and the user answers `n` or `Esc`
- **THEN** the prompt closes and the target file still exists
