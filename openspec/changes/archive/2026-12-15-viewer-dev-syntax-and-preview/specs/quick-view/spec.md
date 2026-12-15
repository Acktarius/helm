## MODIFIED Requirements

### Requirement: Quick View supports rich document previews with immediate cursor cancellation
`Ctrl+Q` Quick View SHALL support the same Markdown, CSV/TSV table, PDF page,
structured key-value (`.env`, `.env.*`, `.ini`, `.properties`, `.editorconfig`),
and bounded pretty-printed JSON/JSONC and XML previews as F3 `internal-viewer`,
and SHALL cancel in-flight document parsing, formatting, or PDF page rendering
immediately when the active pane cursor moves to another row.

#### Scenario: Rapid cursor movement cancels stale Quick View PDF render
- **WHEN** Quick View is open and the cursor moves rapidly past a large `.pdf` onto a `.txt` file
- **THEN** the stale PDF render cancels cleanly and Quick View displays the `.txt` file without lag or stale frame overwrites

#### Scenario: Switching PDFs starts a fresh scroll window
- **WHEN** the cursor moves to another PDF after scrolling in Quick View
- **THEN** Quick View starts at the new PDF's first page and discards late answers from the previous PDF

#### Scenario: Quick View renders a formatted `.env` and updates cleanly on cursor move
- **WHEN** Quick View is open in `Preview` (`Auto`) mode and the cursor lands on `.env` then moves to `package.json`
- **THEN** Quick View renders the structured key-value preview for `.env`, discards any stale preview work when the cursor moves, and renders the formatted JSON preview for `package.json`
