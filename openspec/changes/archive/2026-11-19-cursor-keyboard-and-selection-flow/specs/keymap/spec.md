## ADDED Requirements

### Requirement: Filename quick search and preview-content search are distinct
Filename quick search SHALL use the configured typing mode only while a file list owns keyboard input. Explicit shortcuts SHALL retain their commands. The existing preview-content search SHALL be clearly named as searching within the preview, with compatible routing for existing bindings.

#### Scenario: A preview shortcut keeps its meaning
- **WHEN** the existing preview-content search shortcut executes
- **THEN** it opens search within the preview and is labeled accordingly rather than implying filename search
