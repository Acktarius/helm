## ADDED Requirements

### Requirement: The picker shows alias paths before opening them
When core classifies the picker's entry text as an alias path, the Favorites & folders picker SHALL show one Open path result in place of search results. The result SHALL name the favorite's label, the typed alias path and the resolved destination, including the saved connection's name for a remote target. It SHALL be activatable through every 8b destination mode. Bounded alias completions SHALL be listed while the alias is incomplete. Tab SHALL accept the highlighted completion. Typed errors SHALL appear inline with their suggestions and the `./@name` hint, and the query SHALL be kept. Typing SHALL NOT connect or navigate. A stale resolution at Enter SHALL show the new destination and SHALL wait for another deliberate activation. The picker SHALL render core's classification and SHALL NOT parse `@` in the frontend.

#### Scenario: Open an alias sub-path in the other pane
- **WHEN** the user types `@proj/src` and chooses Open → Other pane
- **THEN** the other pane lists the resolved `src` folder, and the source pane's folder, selection and focus are unchanged

#### Scenario: Switch an alias path to an existing inactive tab
- **WHEN** a resolved alias path or selected native child matches an inactive folder tab and the user chooses Open → Switch to existing tab
- **THEN** the picker submits core's exact matching pane, tab ID and route generation with the displayed alias expectation, and core switches to that tab without creating a tab or reconstructing the target from display text; default Enter and the other four open modes retain their meanings

#### Scenario: Stale alias switch uses only current target tab matches
- **WHEN** an alias switch to target A is refused after the alias changes to B
- **THEN** the picker displays B and waits for another deliberate action; Switch and Retry use only B's typed tab observations, and no switch is submitted if B has no matching tab

#### Scenario: Literal @ folder through the escape
- **WHEN** the user types `./@types` in a pane whose folder contains `@types`
- **THEN** the picker offers 8b's ordinary Open path result for that relative folder and no alias result

### Requirement: `@` can be typed on every keyboard layout
Picker, transfer destination and Find root fields SHALL accept `@` and other printable characters produced through AltGr, dead keys or an IME as text. This SHALL hold where the platform reports AltGr as Ctrl+Alt. A composed character SHALL NOT resolve or execute a workspace chord, and composition SHALL NOT submit the field.

#### Scenario: AltGr produces @ on a Slovenian layout
- **WHEN** the user presses AltGr+V with a Slovenian layout on Windows in the picker's field
- **THEN** `@` is inserted, alias completion starts, and no Ctrl+Alt+V command runs

### Requirement: Find root shows its resolved alias
The desktop Find "Search in" field SHALL show the resolved root of an alias path before a search starts. It SHALL report typed alias errors next to the field without starting or replacing a search. For a remote alias it SHALL state that the connection is not open, without connecting.

#### Scenario: Unknown alias does not replace results
- **WHEN** a search has results and the user starts another with root `@nosuch`
- **THEN** the field shows the unknown-alias error, and the earlier search session and results remain

### Requirement: Alias paths have native desktop acceptance
Native desktop acceptance SHALL drive alias entry, completion, open in the current pane, open in a new tab, open in the other pane, the `./@name` escape, unknown-alias errors and a stale resolution through the real gateway. It SHALL assert the destination listings and unchanged source selection, not only the displayed text. Keyboard-layout entry of `@` SHALL be checked natively on Windows and recorded with its platform coverage.

#### Scenario: Native alias navigation asserts state
- **WHEN** the native fixture opens `@proj/src` from the picker and the toolbar entrance
- **THEN** the exact destination listing is asserted, and a later fresh desktop resolves the same alias identically
