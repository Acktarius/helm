## ADDED Requirements

### Requirement: The shell owns splitter presentation state without owning panel domain state
The desktop shell MAY hold the live pane percentage and pointer geometry needed to render a drag, but SHALL continue to obtain paths, tabs, cursor, selection, sort, and filter from core. Splitter input SHALL update only geometry and the typed settings command; it MUST NOT mutate workspace state through a frontend-only path.

#### Scenario: Resize leaves workspace state unchanged
- **WHEN** the splitter is dragged and a fresh Workspace query is made
- **THEN** pane paths, tabs, cursor, and selection are unchanged while the rendered widths differ

#### Scenario: Domain mutation still crosses the bridge
- **WHEN** modifier selection or direct tab activation occurs beside the splitter
- **THEN** it reaches core through the common command path rather than changing a SolidJS copy

### Requirement: Pane and tab controls expose stable interaction hooks
The desktop frontend SHALL expose stable selectors and accessible names for tab activation, tab closing, and the pane separator so real-webview tests and assistive technology do not depend on volatile CSS classes.

#### Scenario: Playwright locates interaction controls
- **WHEN** the desktop renders two panes with multiple tabs
- **THEN** the separator and each tab's activate and close action can be located by stable semantics
