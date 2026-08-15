## ADDED Requirements

### Requirement: Desktop rows remain contained by the native window
The desktop SHALL size its shared top-level layout track within the native
window viewport. The pane row, both panes, separator, and function-key bar MUST
shrink with that track rather than increasing the document width or clipping
the right-hand pane. Pane-local container queries SHALL continue to adapt each
pane's columns from its rendered pane width.

#### Scenario: Opening at the default window size fits all desktop rows
- **WHEN** Helm opens at its configured default native window size
- **THEN** the pane row and function-key bar fit within the viewport, and both panes plus the separator exactly consume the pane row width

#### Scenario: Native resize reflows the existing two-pane layout
- **WHEN** the native window becomes narrower or wider
- **THEN** both panes resize within the viewport and each pane selects responsive columns from its own rendered width without document-level horizontal overflow
