## MODIFIED Requirements

### Requirement: Undo is offered honestly
The dialog SHALL enable Undo only when the global undo query reports a ready
slot whose source job id matches the dialog's completed apply job. The action
SHALL dispatch `file.undo`. If another action replaced the slot, the dialog
SHALL disable Undo and explain that a newer action replaced it. After a
successful undo the dialog SHALL reflect that the slot is spent.

#### Scenario: Undo before completion is unavailable
- **WHEN** an apply job is still running
- **THEN** Undo is disabled and the dialog explains it becomes available when the job completes

#### Scenario: Single-shot global undo
- **WHEN** the dialog's completed apply owns the global slot and the user activates Undo
- **THEN** `file.undo` is dispatched, a fresh listing query shows the original names, and Undo is disabled thereafter

#### Scenario: Dialog never undoes a newer action
- **WHEN** another file job replaces the dialog's apply job in the global slot
- **THEN** the dialog disables its Undo control and dispatches no command from that control
