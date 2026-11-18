## ADDED Requirements

### Requirement: Initial folder reads reveal one complete sorted listing
While core reports an active initial directory read, the desktop SHALL hold content rows and their virtual scroll extent back and show “Reading folder…” with a live entry count. It SHALL keep its viewport mounted, navigation usable, and expose cancellation. Successful completion SHALL reveal the bounded directories-first sorted window without an intermediate file-only list. Cached completed refreshes and Find results SHALL retain their existing visible rows/streaming behavior. Failed or cancelled reads SHALL expose retained partial rows with explicit terminal state rather than empty-success copy.

#### Scenario: Files arrive before folders
- **WHEN** the first read yields many files before any directory
- **THEN** only the reading state and growing count appear until completion, when directories precede files

#### Scenario: A filtered initial read keeps truthful progress
- **WHEN** the active filter or hidden-entry policy excludes entries during an initial read
- **THEN** the reading count still reflects entries read rather than matching rows

#### Scenario: Navigation or cancellation interrupts reading
- **WHEN** the user leaves or cancels an initial read
- **THEN** navigation remains usable and cancellation exposes retained rows with cancelled state without later revealing a stale source

#### Scenario: Refresh and Find preserve established presentation
- **WHEN** a complete cached folder is refreshed or Find results stream
- **THEN** existing rows remain visible rather than switching to an initial-folder placeholder

#### Scenario: Reading fails after partial results
- **WHEN** an initial read fails after entries land
- **THEN** the failure stays visible and retained rows can be inspected without an empty-success message

## MODIFIED Requirements

### Requirement: A stalled listing can be cancelled from the pane
The panel SHALL present a Cancel control whenever enumeration is Stalled or an initial directory read is active. It SHALL NOT present it in other states. Activating it SHALL dispatch the typed cancel-listing command for that pane's active tab.

The Cancel control SHALL sit with the centred loading presentation rather than occupying the full pane width or displacing the file list.

Cancel SHALL be reachable as a pane control only; this requirement adds no command registry entry and no key binding.

#### Scenario: Cancel is available throughout initial reading
- **WHEN** an initial directory enumeration is Loading, Streaming, Slow or Stalled
- **THEN** the pane presents Cancel alongside its reading state

#### Scenario: Cancel appears only when stalled
- **WHEN** enumeration is Streaming or Slow and no initial directory read is active
- **THEN** no Cancel control is presented

#### Scenario: Cancel dispatches the typed command
- **WHEN** initial reading or a stalled enumeration has its Cancel control activated
- **THEN** the panel dispatches the cancel-listing command addressed to that pane's active tab
