## ADDED Requirements

### Requirement: Single rename edits the captured filename inline

Shift+F6 and context-menu Rename SHALL start one inline editor for the current or captured item, regardless of unrelated marks. The full basename SHALL be prefilled. Directories, extensionless files and names with only a leading dot SHALL initially select the whole name; other files SHALL select the portion before the final dot while leaving the entire extension editable. The editor SHALL fit within the filename cell, preserve row height and expose an accessible label. Multi-file rename SHALL remain a separate preview dialog.

#### Scenario: Stem starts selected
- **WHEN** report.pdf enters rename
- **THEN** the editor contains report.pdf with report selected and .pdf editable

#### Scenario: Dotfiles and compound names are deliberate
- **WHEN** rename begins for .bashrc, .config.json, report.tar.gz or a directory named a.b
- **THEN** initial selection is respectively .bashrc, .config, report.tar or the complete directory name

#### Scenario: Marks do not turn rename into a batch
- **WHEN** other files are marked when the current file is renamed
- **THEN** only the captured current file is submitted for rename

### Requirement: Rename input owns keys and retains unfinished drafts

Enter SHALL submit at most one rename and SHALL NOT activate a file; Escape SHALL cancel without writes. IME composition SHALL not submit prematurely. Editing shortcuts SHALL act on text. Click-away, scrolling that recycles the edited row and pane/tab navigation SHALL suspend an unfinished draft without committing or discarding it and expose Resume rename and Discard. At most one draft SHALL exist per workspace. Resume SHALL validate and reveal the original item; another rename or closing the originating tab SHALL require explicit resolution of the existing draft. Unchanged names SHALL close without a job.

#### Scenario: Executable rename never launches
- **WHEN** a runnable file is renamed by pressing Enter in the input
- **THEN** one rename is submitted and the launch fixture produces no marker

#### Scenario: Escape writes nothing
- **WHEN** the draft is changed and Escape is pressed
- **THEN** the original file remains unchanged and the draft closes

#### Scenario: Scrolling preserves the draft
- **WHEN** the edited row would be recycled by scrolling
- **THEN** the editor suspends and Resume restores the draft only on the validated original item

#### Scenario: Composition does not submit
- **WHEN** Enter confirms an active IME composition
- **THEN** composition completes without submitting rename or activating the file

### Requirement: Rename validates identity and exposes errors before success

Core SHALL validate a bounded edit intent against the originating source and current object evidence. Invalid names and preflight collisions SHALL retain the draft with an accessible error. Submitted rename SHALL use the existing operation engine, Ask conflict policy and global Undo; late collisions SHALL require explicit conflict handling and SHALL NOT overwrite implicitly. The UI SHALL prevent duplicate pending submission and resume the draft on refusal/failure. Refresh or disappearance SHALL never move the draft to another row/object; unresolved targets SHALL retain draft text for copy/discard with a reason. Success SHALL follow the renamed destination identity and reveal its new sorted position using operation reconciliation.

#### Scenario: Collision retains the name
- **WHEN** the proposed basename already exists
- **THEN** the draft and error remain and no implicit overwrite happens

#### Scenario: Late collision remains explicit
- **WHEN** a destination appears after preflight but before rename execution
- **THEN** Ask conflict handling applies and success is not reported until a real outcome

#### Scenario: Recycled row cannot steal a draft
- **WHEN** a refresh replaces the target with another item at the same index or basename
- **THEN** no rename is applied to the replacement and the original draft remains recoverable

#### Scenario: Success and Undo preserve identity
- **WHEN** a rename changes sorted position and the supported global Undo is then invoked
- **THEN** focus follows the validated renamed item and Undo restores the original name through the operation engine
