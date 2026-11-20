## ADDED Requirements

### Requirement: Conflict review owns its local keyboard flow without shrinking panes
A newly presented conflict SHALL focus its available Skip action unless another modal owns focus. Its overlay SHALL be centred over the panes with bounded height and scrollable content, without consuming pane layout height and without covering the activity progress bar, the footer or the History and Undo controls. While the question is on screen it SHALL own the keyboard: workspace chords (Tab, F5, F6, F8, Shift+Delete and every other pane command) SHALL NOT reach the panes, and a key pressed while focus is outside the card SHALL return focus to the card and be handled there. Tab and Shift+Tab SHALL cycle within its available controls; Escape SHALL dismiss without deciding. Labelled single-letter answers SHALL act only while focus is inside the card and outside text editing. Skip all SHALL explicitly send Skip with apply-to-all. Unsupported answers SHALL remain unavailable. Closing SHALL restore a connected previous control only if the card still owned focus, and otherwise focus returns to the active pane. Pointer interaction outside the card and other jobs SHALL remain available.

#### Scenario: The safe default has focus
- **WHEN** a collision opens while a pane owns focus
- **THEN** Skip receives focus and Enter skips only the displayed question

#### Scenario: The opening transfer dialog yields to its conflict
- **WHEN** a conflict arrives before its opening transfer dialog closes
- **THEN** the card focuses Skip after that dialog releases focus and does not steal focus from a different modal

#### Scenario: Keyboard and editing ownership
- **WHEN** Tab, Shift+Tab or an answer letter is pressed in the card
- **THEN** focus stays in its controls and the letter answers the displayed job without feeding pane commands; replacement-name typing remains text

#### Scenario: Workspace chords do not act behind the question
- **WHEN** Tab, F8 or Shift+Delete is pressed while a conflict question is on screen
- **THEN** no pane command runs and no second dialog opens; S, O, U, Enter and Esc still answer or dismiss the displayed question

#### Scenario: Dismiss and continue file work
- **WHEN** the user dismisses the card or clicks a pane
- **THEN** no implicit answer is sent, the parked job remains reviewable, and after dismissal or an answer the keyboard returns to the active pane

#### Scenario: Operations closes from its controls
- **WHEN** Escape is pressed inside Operations without another dialog owning it
- **THEN** the drawer closes without dispatching a pane command

### Requirement: Unavailable Undo shortcuts do not submit work
Desktop shell activation of global Undo SHALL consult core status for every configured binding and menu route. If unavailable, it SHALL show the same short explanation as the disabled global button and submit no Undo command. This SHALL NOT intercept native text-editor Undo. Ready activation SHALL still dispatch the shared command, whose guards remain authoritative.

#### Scenario: Windows trash has an honest recovery path
- **WHEN** the last action was native Windows trash without an exact restore receipt and the user activates Undo
- **THEN** the disabled control explains recovery through the Recycle Bin and no reverse job is submitted
