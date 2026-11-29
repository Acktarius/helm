## ADDED Requirements

### Requirement: Desktop viewer renders regex search, Markdown prose, CSV tables, and PDF pages
The desktop F3 viewer and `Ctrl+Q` Quick View SHALL provide a regex toggle in the search bar, a Markdown prose renderer built from typed core blocks (never unescaped HTML), a virtualized CSV/TSV table grid, a PDF page viewport with page controls, and one-key switching back to raw Text or Hex.

#### Scenario: Switching between rendered Markdown and raw Text preserves viewer session
- **WHEN** the user views `README.md` in desktop F3 viewer and toggles from Rendered to Text mode
- **THEN** the viewer displays the raw Markdown source with line numbers and search continues working seamlessly
