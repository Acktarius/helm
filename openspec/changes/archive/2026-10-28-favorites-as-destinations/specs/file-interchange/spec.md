## ADDED Requirements

### Requirement: Favorites are a drop target that never deletes sources
Drags that start in Helm and external OS file drags SHALL be droppable on available favorites through the toolbar Favorites drop menu.

At drop time, Helm SHALL complete the OS drag handshake as a copy handoff that never asks the source application to delete its items. This SHALL hold whatever the later transfer request outcome, and even when that request is a Move.

Dropped external paths SHALL be validated under the existing file-interchange rules and handoff bounds before any request opens. The bounds are 16,384 entries and 8 MiB of encoded paths. A drag that started in Helm SHALL use the chosen set recorded when the drag started.

Hovering the drop menu SHALL NOT navigate a pane, open a folder or resolve anything beyond in-memory favorite records. Malformed, oversized or unsupported drop data SHALL be refused with an actionable reason. No transfer request SHALL open in that case.

#### Scenario: A cancelled request cannot cause source deletion
- **WHEN** files from another application are dropped on a favorite and the transfer request is then cancelled
- **THEN** the drag handshake was completed without a delete request, the source application's files remain, and no job exists

#### Scenario: A Helm Shift-drop moves only after confirmation
- **WHEN** a drag that started in a Helm pane is Shift-dropped on a favorite and the Move request is confirmed
- **THEN** Helm's job moves the recorded items, and the OS handshake never asked any source application to delete them

#### Scenario: Invalid drop data opens nothing
- **WHEN** a drop on a favorite carries a malformed file list, an unsupported URI scheme or more entries than the handoff bound
- **THEN** an actionable refusal is shown and no transfer request or job is created
