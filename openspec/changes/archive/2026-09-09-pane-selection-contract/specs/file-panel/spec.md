## ADDED Requirements

### Requirement: Selection indicators are actionable accessible controls

Each selectable row SHALL expose a named checkbox with core-reported checked state. Pointer activation SHALL toggle exactly that row through core, activate its pane and place its cursor, without invoking a second row action. Modifiers SHALL NOT turn a checkbox click into a range command; checkbox double-click SHALL NOT activate the file. Plain row clicks SHALL retain their cursor-only behavior. Keyboard access SHALL expose checkbox state and the existing core marking commands without a second local selection model.

#### Scenario: Checkbox has a distinct purpose
- **WHEN** the user clicks beta’s checkbox while alpha is marked
- **THEN** beta toggles and alpha remains marked; clicking beta’s filename instead only places the cursor

#### Scenario: Inactive checkbox acts in its own pane
- **WHEN** a checkbox in the inactive pane is clicked
- **THEN** that pane is activated and exactly its intended row toggles

#### Scenario: Checkbox cannot launch a file
- **WHEN** the user double-clicks a runnable file’s checkbox
- **THEN** no file activation or process launch occurs

### Requirement: The footer reports complete selection scope

The footer SHALL render the core whole-selection summary and distinguish hidden selected items and unknown sizes. It MUST NOT derive total selection size or count from mounted rows. An action menu or transfer prompt SHALL identify the selected target name/count consistently with the submitted source scope.

#### Scenario: Totals agree with file outcomes
- **WHEN** 10,000 selected files are copied after scrolling to the end
- **THEN** the displayed count remains 10,000 and agrees with actual affected sources

### Requirement: Ordinary file rows do not behave as text editors

Ordinary filename and metadata cells SHALL use an arrow cursor and suppress browser text selection in the shipped webview, including required WebKit-specific styling. Hover SHALL remain passive. Filename editors, path inputs and text viewers SHALL retain their appropriate text cursor and selection.

#### Scenario: Native list marking selects files only
- **WHEN** the user performs native Shift-click and Ctrl+A over ordinary rows
- **THEN** file marks change without browser text highlights, and the native pointer is an arrow

#### Scenario: Editors remain editable
- **WHEN** the user selects text in a path input or inline rename input
- **THEN** native text selection and the editing cursor remain available
