## MODIFIED Requirements

### Requirement: Hotlist picker overlay
The desktop shell SHALL provide one searchable Favorites & folders picker backed by bounded core favorite/folder queries and shared gateway commands. When `hotlist.go` requires a destination argument, including Ctrl+D, the shell SHALL open this picker rather than the generic name prompt. Search SHALL receive initial focus and the first eligible result SHALL be highlighted without moving DOM focus from the combobox. The picker SHALL support All/Favorites/Recent/Open tabs, direct path entry, bounded asynchronous local completion and stable selected result identity. Workspace chords SHALL NOT execute behind it. Successful Add SHALL survive native desktop restart with the same stable identity and target.

The picker SHALL anchor to its invoking pane's path bar with window clamping or centered fallback, preserve target readability, separate result scrolling from fixed search/actions, and display names, distinguishing paths, sources and explicit pane intent. The first version SHALL preserve existing workspace-refresh typography/themes/icon conventions without treating the synthetic preview as approved pixel evidence.

#### Scenario: Ctrl+D opens the hotlist picker
- **WHEN** the user completes the chord bound to `hotlist.go` without a destination
- **THEN** the Favorites & folders picker is visible with search focused rather than a generic name prompt

#### Scenario: Add current then go
- **WHEN** the user adds the captured directory and selects its favorite
- **THEN** the stable-ID shared command navigates to that folder and no name collision can redirect it

#### Scenario: Added entry survives desktop restart
- **WHEN** the user adds the current directory, stops the desktop and restarts against the same store
- **THEN** the picker returns the same saved ID/label/target and can navigate there

#### Scenario: Background results do not move Enter
- **WHEN** an update arrives after the user establishes a result selection
- **THEN** selection stays on that identity; if it disappears, activation is disabled until the user deliberately selects a replacement

## ADDED Requirements

### Requirement: Favorites have visible and pane-specific GUI entrances
The desktop SHALL expose a labeled Favorites toolbar button beside Locations, an accessible star-and-chevron entrance in each pane's path bar, a Favorites cross-link from Locations and folder/current-path Add to favorites context actions. All entrances SHALL reuse the same picker and shared gateway. Toolbar/keyboard entrances SHALL capture the active pane; pane buttons and context actions SHALL capture their explicitly addressed pane/folder even when inactive. The star entrance SHALL always open the list, never silently toggle saving. Current-folder saved state SHALL offer explicit Edit. Command discovery and Keyboard Help SHALL include favorites/bookmarks/hotlist wording and live bindings.

#### Scenario: Mouse opens the intended inactive pane
- **WHEN** the user clicks Favorites in the right pane while the left pane is active
- **THEN** the picker names the right pane and selecting a folder opens the captured right target

#### Scenario: Saved folder does not change entrance behavior
- **WHEN** the current folder is already a favorite and its pane star is clicked
- **THEN** the picker opens and no favorite is added or removed

### Requirement: Picker actions support explicit destination modes
Enter, a single result click and Open SHALL activate the selected folder in the captured invoking tab. Visible actions SHALL also support new tab, other captured pane, new tab in other pane, existing-tab switching where available, and Copy path. Other-pane actions SHALL preserve source focus/selection. Open tabs results SHALL label their switch action and pane. Repeated activation during a pending action SHALL produce only one intent. Already-current navigation SHALL retain pane state.

#### Scenario: Mouse-only other-pane opening
- **WHEN** a selected favorite is opened using Open → Other pane
- **THEN** the other target changes and the source folder, selection and focus remain unchanged

#### Scenario: Tab result is visibly different
- **WHEN** an Open tabs result points into the right pane
- **THEN** it states that Enter switches to that exact right-pane tab instead of navigating the invoking tab

### Requirement: Favorites management is separate and preserves drafts
Add current SHALL use the captured folder, reveal duplicates by typed target and show persisted success with Edit/Undo. Manage favorites SHALL provide searchable ID-addressed label/path/group/alias/quick-key editing, Add path, keyboard and pointer reorder, group administration and Remove favorite with Undo. Name/group edits and removal SHALL never mutate disk folders. Editing SHALL use explicit Save/Cancel, preserve drafts across resize/error and protect dirty drafts before switching entries or closing. Validation, load/save/conflict/limit errors SHALL be associated with their action/field. An unreadable store SHALL not be presented as an empty collection or overwritten as one.

#### Scenario: Same label remains safe
- **WHEN** the user saves two different folders named `src`
- **THEN** both appear with distinguishing parents and independent editable identities

#### Scenario: Failed save keeps the draft
- **WHEN** saving an edit fails or conflicts with an external revision
- **THEN** prior saved entries and the current draft remain, the cause/retry path is visible and no Saved feedback appears

#### Scenario: Remove is reversible metadata work
- **WHEN** a favorite is removed and immediately undone against the expected revision
- **THEN** the same record/order is restored and its actual folder was never deleted

### Requirement: Picker recovery and focus remain truthful
Empty, one-entry, large-list, no-match, loading, store failure, missing local folder, disconnected remote, forgotten connection and stale-target states SHALL expose cause-appropriate actions while preserving usable query/data. Local navigation failure SHALL keep the prior pane and picker available. Remote connection/trust/sign-in/cancel/recovery SHALL reuse the shared workflow and retain deep folder and captured intent; typing SHALL not connect. Native combobox/listbox semantics, screen-reader selected target announcement, IME/text editing, focus confinement/restoration and nested Escape ownership SHALL be preserved. Outside click SHALL dismiss without activating a background file. Tab SHALL accept an offered path completion only when applicable and otherwise traverse controls normally.

#### Scenario: Disconnected favorite prompts only on Open
- **WHEN** a disconnected remote appears in search and is then explicitly opened
- **THEN** search performs no connection work and Open enters the shared connection flow for that saved deep folder

#### Scenario: Escape preserves file work
- **WHEN** Escape closes a nested Open/recovery surface and then the picker
- **THEN** no hidden workspace command runs and focus returns to the invoking control or pane

#### Scenario: Store failure is not first-run emptiness
- **WHEN** the hotlist store fails to load
- **THEN** the picker shows the diagnostic and recovery, preserves any last valid records and cannot overwrite it through an empty-list Add path

### Requirement: Favorites redesign has native and visual acceptance
The desktop SHALL prove real entry/gateway/pane wiring and persisted effects through the existing native harness, alongside CLI proof of shared behavior. Visual acceptance SHALL cover Daylight/Night, System/neutral Dark compatibility, 1280×800 and 1024×768, 25/50/75 percent pane splits, existing density/icon settings, high DPI/enlarged UI, keyboard and screen-reader behavior and reduced motion. Search/results/actions/full paths SHALL remain reachable without horizontal overflow. Captures SHALL document provenance and comparison; synthetic browser checks SHALL not count as native e2e or final approved goldens.

#### Scenario: Native picker preserves selection
- **WHEN** the native fixture opens a favorite into the other pane from each visible entrance and the keyboard
- **THEN** exact destination listings and unchanged source selection are asserted, not only a success string

#### Scenario: Narrow layout remains usable
- **WHEN** the picker and manager run at narrow splits with enlarged UI
- **THEN** search, selected identity, full-path access and action controls remain reachable and bounded
