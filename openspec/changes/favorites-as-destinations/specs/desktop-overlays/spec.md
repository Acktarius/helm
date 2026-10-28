## ADDED Requirements

### Requirement: The picker offers Copy and Move selection here for folder results
The Favorites & folders picker's Open menu SHALL offer Copy selection here… and Move selection here… for every folder result: favorites, recents, open-tab folders and explicit paths. Each action SHALL name its source pane. It SHALL act on the invoking pane's chosen set, recorded when the action is chosen, with the result resolved as a destination.

An action SHALL be shown disabled, with its reason, when:
- the chosen set is empty or cannot be transferred; or
- the destination is unavailable.

For a remote favorite that is not connected, the reason SHALL say that the favorite must be opened first, for example in the other pane.

Choosing an enabled action SHALL open the transfer request above the picker with the picker's query and selection kept. Cancelling the request SHALL return focus to the picker with its query and selected result unchanged. Confirming SHALL close both surfaces and return focus to the invoking pane. A refused capture SHALL keep the picker open and show the reason.

#### Scenario: Keyboard journey to a copy destination
- **WHEN** the user selects files in the left pane, presses Ctrl+D, types `archive`, and chooses Copy selection here on favorite Archive
- **THEN** the transfer request opens prefilled with Archive's path, names the left pane as the source, and no job exists

#### Scenario: Cancelling returns to the picker
- **WHEN** a transfer request opened from the picker is cancelled
- **THEN** the picker is shown again with the same query and selected result, and no job exists

#### Scenario: Disabled action explains itself
- **WHEN** the highlighted favorite is a remote whose connection is not mounted
- **THEN** Copy selection here is disabled with a reason saying to open the favorite first, and no connection attempt starts

#### Scenario: Other-pane source is honored
- **WHEN** the picker was opened from the right pane's Favorites entrance while the left pane is active
- **THEN** Copy selection here records the right pane's chosen set and the request names the right pane

### Requirement: The toolbar Favorites control accepts drops through a spring-loaded menu
During a drag that started in Helm or in another application, the toolbar Favorites control SHALL be a drop target that shows feedback that holding opens the favorites.

After 600 ms of continuous hover, a drop menu SHALL open anchored to the control and clamped to the window. The 600 ms SHALL be measured as elapsed time, not counted in motion events. The menu SHALL list:
- favorites in saved order, with one-level groups as non-droppable section headings;
- each entry's label, distinguishing path and availability;
- bounded pages of 50, loaded as the list auto-scrolls when the pointer rests within 24 px of its top or bottom edge.

Hovering an available entry SHALL show the feedback a drop would produce: Copy to label… or Move to label…. The ellipsis signals that a confirmation follows. An unavailable entry SHALL refuse the drop and show its reason.

The menu SHALL close:
- 400 ms after the pointer leaves both the control and the menu;
- immediately on drop, drag end, cancellation or a drag error.

Opening and scrolling the menu SHALL perform no listing, metadata or network I/O. Hovering SHALL NOT navigate any pane or open any folder. An empty collection SHALL show that no favorites exist yet and that dropping one folder on Favorites saves it.

During the mandatory 600 ms continuous control hover, the shell MAY privately prepare one cache-only page of 50 favorites. It SHALL publish no menu, rows or entry feedback before the spring fires. Leaving before opening or replacing the gesture SHALL discard that preparation; reentry SHALL start a new full dwell and fresh observation. A slow preparation SHALL use the ordinary loading state after the spring without duplicating its query. The prepared availability is advisory at query time; actual drop SHALL resolve the current stable favorite ID and validate before writing.

#### Scenario: A held hover opens the menu
- **WHEN** a drag rests over the toolbar Favorites control for 600 ms without moving
- **THEN** the drop menu opens listing favorites in saved order with group sections

#### Scenario: A passing drag does not open the menu
- **WHEN** a drag crosses the control and leaves it in less than 600 ms
- **THEN** no drop menu opens and no feedback remains

#### Scenario: Feedback names the pending confirmation
- **WHEN** the pointer hovers favorite Archive in the drop menu with Shift held during a drag that started in Helm
- **THEN** the feedback reads Move to Archive… and a drop there opens a Move transfer request

#### Scenario: Unavailable entries refuse the drop
- **WHEN** a drop lands on a favorite whose saved connection is not mounted
- **THEN** no transfer request opens, no connection attempt starts, and the reason is shown

#### Scenario: Every terminal path closes the menu
- **WHEN** a drag over the open drop menu is dropped, cancelled with Escape, ends outside the window or fails
- **THEN** the menu and all drop feedback are removed

### Requirement: Dropping one folder on the Favorites control offers to save it
A drop on the Favorites control itself, not on a menu entry, SHALL offer to save the dropped folder when exactly one folder was dropped. The offer SHALL:
- name the folder;
- place focus on Save;
- save through the ordinary favorite Add path, including its remote save-connection flow; and
- show saved feedback with Edit and Undo only after persistence succeeds.

An already-saved folder SHALL reveal its existing favorite rather than add a duplicate. Cancelling SHALL leave the store unchanged. Dropping files, several items, or a location that cannot be saved SHALL show no save offer. Instead the user SHALL be told to drop on a favorite to copy, or to drop a single folder to save it.

#### Scenario: One dropped folder is offered and saved
- **WHEN** a single folder row dragged from a Helm pane is dropped on the Favorites control and the user presses Enter
- **THEN** the folder is saved as a favorite, the saved feedback appears after persistence, and a restarted desktop lists it

#### Scenario: Files are not saved
- **WHEN** two files are dropped on the Favorites control
- **THEN** no save offer appears, the store is unchanged, and the drop-target guidance is shown

#### Scenario: Cancelling the offer changes nothing
- **WHEN** the save offer for a dropped folder is cancelled
- **THEN** no favorite is added and the store revision is unchanged

### Requirement: Favorites as destinations has native and visual acceptance
Native acceptance SHALL run on the existing Linux real-webview harness with real XTest input, and each flow SHALL assert its domain outcome:
- choosing a suggestion in the destination field and then confirming;
- Enter confirming literal text without substitution;
- picker Copy and Move selection here, including cancellation returning to the picker;
- a Helm-origin drag held over the control, then dropped on an entry, then confirmed;
- an external drop from the harness's foreign drag source, followed by both confirmation and cancellation;
- the dropped-folder save offer, followed by a restart.

The domain outcomes to assert are destination bytes, source presence or absence, the queue's job count and the persisted favorites. DOM-only assertions SHALL NOT satisfy these claims. Native drag on Windows and macOS SHALL be recorded as manually verified or unverified, with the platform named. It SHALL NOT be claimed as automated. New surfaces SHALL be captured in Daylight and Night at 1280×800 and 1024×768 before any golden is created.

#### Scenario: Native drop then confirm lands bytes
- **WHEN** the harness holds a native drag over the Favorites control, drops on a favorite entry and confirms the request
- **THEN** the favorite's folder contains the source bytes, the source remains for a copy, and exactly one job completed

#### Scenario: Cancelled external drop leaves everything intact
- **WHEN** the harness drops external files on a favorite and cancels the request
- **THEN** the foreign source still has its files, the destination is unchanged and no job exists
