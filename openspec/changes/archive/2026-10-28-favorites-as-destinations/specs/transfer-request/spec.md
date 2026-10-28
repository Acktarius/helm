## MODIFIED Requirements

### Requirement: Routes other than the function keys keep their existing behaviour
Transfers invoked by dropping onto a pane, or onto a folder row that is visible
in a pane, SHALL continue to submit without opening the transfer request dialog.

The dialog exists to supply or review a destination that the invocation did not
make visible in a pane. A drop onto a pane or one of its visible folder rows
already names a visible target, and interrupting it would make direct
manipulation slower than the keyboard. Drops onto favorites SHALL open the
transfer request as specified by the favorite-drop requirement.

#### Scenario: A drop does not open the dialog
- **WHEN** the user drops a selection onto a pane or onto a folder row that is
  visible in a pane
- **THEN** the transfer is submitted directly and no transfer request dialog
  appears

## ADDED Requirements

### Requirement: The destination field suggests favorites without changing what Enter confirms
The transfer request's destination field SHALL offer matching favorites when its text is non-empty plain text. Plain text means text that the shared path parser does not recognize as an explicit local path or a supported remote address. The unedited prefill and any explicit path text SHALL NOT produce favorite suggestions. Suggestions SHALL come from the destination mode of the shared folder search, and replies for superseded text SHALL be ignored.

No suggestion SHALL be highlighted when the list appears. The user SHALL move into the list with Down, or choose a suggestion with the pointer. Choosing an available suggestion SHALL replace the field text with that suggestion's editable destination text, which ends in a path separator, and SHALL return focus to the field. Choosing SHALL NOT confirm the request, create a job or start a connection. Enter with no highlighted suggestion SHALL confirm the literal field text exactly as it would without suggestions. Escape SHALL close an open suggestion list before it dismisses the dialog. A suggestion that cannot serve as a destination SHALL be shown with its reason and SHALL NOT be choosable. After a choice, later edits SHALL be interpreted as ordinary field text.

#### Scenario: Enter confirms the literal text, not a suggestion
- **WHEN** the user types `archive`, a favorite named Archive is suggested, and the user presses Enter without moving into the suggestions
- **THEN** the request is confirmed for the literal text `archive` under the dialog's normal interpretation, and no favorite's path is substituted

#### Scenario: Choosing a suggestion only fills the destination
- **WHEN** the user moves to the suggestion for favorite Archive and presses Enter
- **THEN** the field contains Archive's exact path ending in a separator, the dialog states that the items go into that directory, no job exists, and a further Enter is required to confirm

#### Scenario: Rename-on-copy text is not hijacked
- **WHEN** one file is selected, the user types `report-v2.docx`, and no favorite matches that text directly
- **THEN** no suggestion list appears, the literal text `report-v2.docx` is preserved, and Enter follows the dialog's normal destination validation without substituting a favorite's path

#### Scenario: Path text shows no favorite suggestions
- **WHEN** the field holds the prefilled inactive-pane directory or any explicit path the user typed
- **THEN** no favorite suggestions are shown

#### Scenario: A disconnected remote favorite cannot fill the field
- **WHEN** a matching favorite's saved connection is not connected
- **THEN** its suggestion states that it is not connected, choosing it leaves the field unchanged, and no connection attempt starts

### Requirement: A transfer request can open for a chosen destination with a recorded source set
A transfer request opened from a destination route SHALL be prefilled with that destination's editable text. The destination routes are a picker Copy or Move selection here action, and a drop onto a favorite. Opening the request SHALL NOT create a job.

The request's source set SHALL be recorded when the route is invoked and SHALL NOT change afterwards:
- For a pane, the source set is that pane's chosen set: the selection, otherwise the cursor row. It is recorded through the existing bounded, stale-checked capture.
- For a drop, the source set is the dropped items.

The dialog SHALL name the source's origin: the left pane, the right pane, or dropped items. It SHALL show this alongside its operation, count and size summary.

Confirming SHALL submit exactly the recorded set to the confirmed destination. Abandoning SHALL leave no job and write nothing. The destination SHALL remain editable, with the same suggestions and validation as a request opened by F5 or F6.

A request SHALL NOT open when:
- the chosen set is empty;
- the chosen set consists only of the synthetic parent entry;
- the pane shows no file rows; or
- the capture is refused as stale.

In each of these cases the reason SHALL be reported. A source that disappears after recording SHALL be reported through the job's normal per-item outcome, never skipped silently.

#### Scenario: Confirming submits the set that was recorded
- **WHEN** the right pane has two selected files, the user chooses Copy selection here on favorite Archive, and the right pane's listing changes before confirmation
- **THEN** confirming submits exactly the two recorded files into Archive, and the dialog named the right pane as their source

#### Scenario: Abandoning a prefilled request creates nothing
- **WHEN** the user dismisses a request opened from a favorite
- **THEN** no job exists, the queue is unchanged and nothing has been written

#### Scenario: Nothing to transfer opens no request
- **WHEN** nothing is selected and the invoking pane's cursor is on the synthetic parent entry
- **THEN** no request opens and the reason states that there is nothing to copy or move

#### Scenario: A stale capture is refused
- **WHEN** the invoking pane's listing is replaced while its chosen set is being recorded
- **THEN** no request opens and the refusal reports the changed source, without substituting another set

### Requirement: Drops onto a favorite open the transfer request
A drop onto an available favorite SHALL open a transfer request instead of submitting a job. The drop's items SHALL be the recorded source set, and the favorite SHALL be the prefilled destination. The operation SHALL be Copy unless the drag started in Helm and ended with Shift held and Ctrl not held, which SHALL request Move. Drops that come from outside Helm SHALL always request Copy.

Drops onto a pane, or onto a folder row that is visible in a pane, SHALL keep submitting directly under their existing rules. Among direct-manipulation routes, only a drop onto a favorite opens the dialog: its destination is not visible in any pane at the moment of the drop.

#### Scenario: A drop onto a favorite waits for confirmation
- **WHEN** files are dropped on favorite Archive in the Favorites drop menu
- **THEN** a transfer request opens prefilled with Archive, and no job exists until the user confirms it

#### Scenario: Shift-drop from Helm requests a move
- **WHEN** a drag that started in a Helm pane ends on an available favorite with Shift held and Ctrl not held
- **THEN** the request that opens is a Move

#### Scenario: External drops request a copy
- **WHEN** files dragged from another application are dropped on a favorite with Shift held
- **THEN** the request that opens is a Copy

#### Scenario: Pane drops keep their direct behavior
- **WHEN** files are dropped on the opposite pane or on one of its visible folder rows
- **THEN** the transfer is submitted directly and no transfer request dialog appears

### Requirement: One destination activation opens at most one request
Repeated activation of the same destination route while a request is opening or open SHALL NOT open a second request or create a job. Repeated activation means a second click, Enter or key press. The only way a destination route can submit is to confirm its request.

#### Scenario: Double activation opens one dialog
- **WHEN** Copy selection here is activated twice in quick succession
- **THEN** exactly one transfer request dialog exists and no job has been created
