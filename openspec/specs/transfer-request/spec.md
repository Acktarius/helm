# transfer-request Specification

## Purpose
Let users review and edit a proposed copy or move destination before a job exists, with shared validation and explicit confirmation across frontends.

## Requirements

### Requirement: A copy or move invoked from the function keys is confirmed before it starts
Invoking copy or move from the function-key surface SHALL open a transfer
request dialog and SHALL NOT create a job until the user confirms it. Abandoning
the dialog SHALL leave no job, no partially written destination and no queue
entry.

Helm is an orthodox dual-pane manager, and every manager in that lineage
confirms a transfer before it starts. The confirmation step is also the only
place a destination can be corrected or a single item renamed while the
transfer is still hypothetical.

#### Scenario: Confirming creates exactly one job
- **WHEN** the user invokes copy with a selection and confirms the dialog
- **THEN** exactly one job is submitted, carrying the destination the dialog
  showed at the moment of confirmation

#### Scenario: Abandoning creates nothing
- **WHEN** the user invokes copy and dismisses the dialog without confirming
- **THEN** no job exists, the queue is unchanged, and nothing has been written

#### Scenario: The dialog does not block the rest of the application
- **WHEN** the transfer request dialog is open while another job is running
- **THEN** that job continues to run and report progress

### Requirement: The destination is editable and pre-filled from the inactive pane
The dialog SHALL pre-fill the destination with the inactive pane's current
directory and SHALL allow the user to edit it as a full path before confirming.

Pre-filling preserves the dual-pane model's central affordance; editing is what
makes the pre-filled value a proposal rather than a constraint.

#### Scenario: The inactive pane supplies the default
- **WHEN** the transfer request dialog opens
- **THEN** the destination field contains the inactive pane's directory

#### Scenario: An edited destination is the one used
- **WHEN** the user replaces the destination with a different directory and
  confirms
- **THEN** the submitted job targets the edited destination, not the inactive
  pane's

### Requirement: A single item is renamed by editing the destination path
With exactly one item selected, a destination naming an existing directory, or ending in a path separator, SHALL be a destination directory.
Any other path SHALL be interpreted as a new name for that item. When more than
one item is selected, the destination SHALL always be interpreted as a directory
and each item SHALL keep its own name.

The dialog SHALL show which interpretation it will apply before the user
confirms.

A single field that means "directory" sometimes and "new name" other times is
the orthodox convention and the reason rename-on-copy needs no separate command.
It is also genuinely ambiguous for a single file whose target directory does not
exist yet, which is why the interpretation is required to be visible rather than
discovered after the fact.

#### Scenario: One item to a new name
- **WHEN** one file is selected and the destination is edited to a path whose
  last segment is not an existing directory and does not end in a separator
- **THEN** the item is transferred under that last segment as its new name

#### Scenario: One item into a directory
- **WHEN** one file is selected and the destination names an existing directory
- **THEN** the item is transferred into that directory under its original name

#### Scenario: Many items always target a directory
- **WHEN** several items are selected and the destination does not name an
  existing directory
- **THEN** the destination is treated as a directory to be used for all of them
  and no item is renamed

#### Scenario: The interpretation is visible before confirming
- **WHEN** the destination field is edited so that the interpretation changes
- **THEN** the dialog states the interpretation it will apply, before
  confirmation

### Requirement: The dialog states what is about to happen
The dialog SHALL identify the operation, how many items it covers, and their
total size when known. Where a total is not known it SHALL say so rather than
display a zero or an estimate presented as fact.

A confirmation step that does not say what is being confirmed is a keystroke,
not a safeguard.

#### Scenario: The summary describes the selection
- **WHEN** the dialog opens for a multi-item copy
- **THEN** it states that the operation is a copy, how many items it covers, and
  their total size

#### Scenario: An unknown total is stated as unknown
- **WHEN** the selection's total size cannot be determined
- **THEN** the dialog reports the size as unknown and does not display a
  fabricated number

### Requirement: The dialog is fully operable from the keyboard
The dialog SHALL be confirmable and dismissable from the keyboard alone, SHALL
place initial focus in the destination field, and SHALL return focus to the
invoking surface when dismissed.

The function-key bar is a keyboard surface; a dialog reachable by F5 but
requiring a pointer to leave would break the workflow it is part of.

#### Scenario: Confirm and dismiss without a pointer
- **WHEN** the user invokes copy and uses only the keyboard
- **THEN** the destination can be edited, the transfer confirmed, and the dialog
  dismissed without a pointer

#### Scenario: Focus returns after dismissal
- **WHEN** the dialog is dismissed
- **THEN** focus returns to the surface that invoked it

### Requirement: An invalid destination is refused before a job exists
The dialog SHALL refuse to confirm a destination that cannot receive the
transfer, and SHALL state why. Refusal SHALL leave the dialog open with the
destination still editable.

Catching an unusable destination here turns a failed job into a corrected
keystroke.

#### Scenario: A refused destination keeps the dialog open
- **WHEN** the user confirms a destination that cannot receive the transfer
- **THEN** no job is created, the dialog stays open with the reason shown, and
  the destination remains editable

#### Scenario: A destination that must not be its own source
- **WHEN** the destination resolves to a location that would make the transfer
  meaningless or destructive, such as a directory being copied into itself
- **THEN** the dialog refuses it and states why

### Requirement: Routes other than the function keys keep their existing behaviour
Transfers invoked by direct manipulation, such as drag and drop, SHALL continue
to submit without opening the transfer request dialog.

The dialog exists to supply a destination that the invocation did not. A drop
already names its target unambiguously, and interrupting it would make direct
manipulation slower than the keyboard.

#### Scenario: A drop does not open the dialog
- **WHEN** the user drops a selection onto a target
- **THEN** the transfer is submitted directly and no transfer request dialog
  appears
