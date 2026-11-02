## ADDED Requirements

### Requirement: Terminal path entry accepts alias paths
The terminal Favorites & folders picker and the search form's root field SHALL submit their entry text to core and render core's alias classification. Rendering SHALL cover the Open path result with the favorite label and resolved destination, bounded alias completions, Tab acceptance, and typed errors with suggestions and the `./@name` hint. The TUI SHALL NOT keep its own alias parser, index or store. Every 8b destination mode SHALL be available for an alias Open path result. A stale resolution at Enter SHALL show the new destination and wait for another deliberate activation. These text fields SHALL accept `@` and other printable characters that the terminal reports with Ctrl+Alt modifiers because they were produced through AltGr, and such characters SHALL NOT resolve as chords.

#### Scenario: AltGr @ reaches the picker
- **WHEN** the terminal delivers `@` with Ctrl+Alt modifiers while the picker's field has focus
- **THEN** `@` is inserted and alias completion starts, instead of the key being ignored or run as a chord

#### Scenario: Alias sub-path opens through the packaged binary
- **WHEN** the pseudo-terminal acceptance loop types `@proj/src` and presses Enter
- **THEN** the captured pane lists the exact fixture `src` folder, and `./@types` still opens the literal relative folder
