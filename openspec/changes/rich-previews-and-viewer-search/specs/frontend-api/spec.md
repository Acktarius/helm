## ADDED Requirements

### Requirement: API exposes viewer regex search and bounded rich-preview snapshots
`helm-api` SHALL expose additive `regex` search parameters on viewer search commands and bounded response types for Markdown blocks, CSV/TSV table windows, and PDF page previews/navigation, guarded by the API schema snapshot.

#### Scenario: API snapshot covers viewer regex and rich-preview contracts
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive viewer search and rich-preview shapes match the committed snapshot
