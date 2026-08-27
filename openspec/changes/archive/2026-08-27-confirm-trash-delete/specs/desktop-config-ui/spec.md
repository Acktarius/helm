# desktop-config-ui delta — confirm-trash-delete

## ADDED Requirements

### Requirement: Trash is confirmable from the desktop

When `file.trash` is refused for want of confirmation, the shell SHALL present
a prompt through the same confirm-delete gate the permanent delete uses —
naming what would be trashed and showing the refusal's core-produced reason
whole — and on acceptance SHALL re-issue `file.trash` as confirmed. The prompt
wording for `file.trash` SHALL say the deletion goes to the trash and SHALL
NOT claim permanence; when core's reason states that some targets would be
permanently deleted (the ADR-0029 fallback), that reason SHALL be visible in
the prompt. The gate's single-prompt and staleness rules apply to trash
exactly as they do to permanent delete.

The desktop Config UI's safety surface SHALL expose a keyboard-operable
toggle for the confirm-trash setting beside the existing
confirm-permanent-delete one, writing through the typed settings command.

#### Scenario: An unconfirmed trash prompts

- **WHEN** the trash chord (F8 or Delete) is pressed with the confirm-trash
  setting at its default
- **THEN** a prompt appears naming the target with trash wording, and nothing
  is trashed yet

#### Scenario: Accepting the prompt trashes

- **WHEN** the trash prompt is accepted
- **THEN** the same target leaves its location through the ordinary queued
  trash job

#### Scenario: Dismissing the prompt trashes nothing

- **WHEN** the trash prompt is dismissed
- **THEN** the target still exists

#### Scenario: The fallback reason is shown

- **WHEN** core's refusal reason names targets that cannot go to the OS trash
  and would be permanently deleted
- **THEN** the prompt displays that reason text whole

#### Scenario: Disabling confirmation restores the direct path

- **WHEN** the confirm-trash setting is off and the trash chord is pressed
  over targets that all resolve an OS path
- **THEN** the trash proceeds without a prompt

#### Scenario: The Config UI toggles confirm-trash

- **WHEN** a keyboard user flips the confirm-trash toggle in the Config UI
- **THEN** the stored `[safety] confirm_trash` value changes accordingly and
  reopening shows the stored value
