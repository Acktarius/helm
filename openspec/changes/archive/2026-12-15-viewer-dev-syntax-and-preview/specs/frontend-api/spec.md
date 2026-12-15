## MODIFIED Requirements

### Requirement: API exposes viewer regex search and bounded rich-preview snapshots
`helm-api` SHALL expose additive `regex` search parameters on viewer search
commands, additive syntax span kinds (`key`, `type`, and `operator` alongside
`keyword`, `comment`, `string`, and `number`), and bounded response types for
Markdown blocks, CSV/TSV table windows, PDF page previews/navigation, structured
key-value previews, and formatted syntax-highlighted text previews (with typed
fallback reasons), all guarded by the API schema snapshot and regenerated
desktop bindings.

#### Scenario: API snapshot covers viewer regex and rich-preview contracts
- **WHEN** API schema snapshot tests run
- **THEN** the additive viewer search, syntax span kinds, and rich-preview shapes
  match the committed snapshot
