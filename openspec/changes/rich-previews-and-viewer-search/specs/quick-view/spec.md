## ADDED Requirements

### Requirement: Quick View supports rich document previews with immediate cursor cancellation
`Ctrl+Q` Quick View SHALL support the same Markdown, CSV/TSV table, and PDF page previews as F3 `internal-viewer` and SHALL cancel in-flight document parsing or PDF page rendering immediately when the active pane cursor moves to another row.

#### Scenario: Rapid cursor movement cancels stale Quick View PDF render
- **WHEN** Quick View is open and the cursor moves rapidly past a large `.pdf` onto a `.txt` file
- **THEN** the stale PDF render cancels cleanly and Quick View displays the `.txt` file without lag or stale frame overwrites

#### Scenario: Switching PDFs starts a fresh scroll window
- **WHEN** the cursor moves to another PDF after scrolling in Quick View
- **THEN** Quick View starts at the new PDF's first page and discards late answers from the previous PDF
