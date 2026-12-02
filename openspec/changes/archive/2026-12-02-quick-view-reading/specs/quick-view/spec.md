## ADDED Requirements

### Requirement: Desktop Quick View can fill the shell

The desktop SHALL offer an expand control and keyboard shortcut for any Quick View content. Expansion SHALL keep the mounted reader, file mode and current PDF page, confine input to the reader, and return to the split with Escape.

#### Scenario: Expand a PDF and resume file browsing
- **WHEN** a reader expands Quick View on a later PDF page and presses Escape
- **THEN** the split returns with that PDF page visible and the source listing ready for keyboard input

### Requirement: Desktop document controls share a toolbar

Desktop Quick View SHALL indicate the selected inspection mode, keep its size control available for every format, and group document-specific navigation with the mode controls. Markdown SHALL visually distinguish headings, code and quotations. Tables SHALL provide distinct headers and row tracking.

#### Scenario: Navigate a table
- **WHEN** the reader enters a row number and presses Enter or advances the column window
- **THEN** the table shows the requested data with its corresponding column headings
