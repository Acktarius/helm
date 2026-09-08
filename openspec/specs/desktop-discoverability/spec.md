# desktop-discoverability Specification

## Purpose
TBD - created by archiving change v2-b-mouse-pane-interactions. Update Purpose after archive.
## Requirements
### Requirement: The dual-pane splitter is visible, bounded, and accessible
The desktop SHALL render a visible separator between the two file panes. A pointer drag SHALL resize the panes continuously, and the focused separator SHALL support keyboard resizing. The split SHALL remain within 25–75 percent so neither pane can be collapsed or made unusable.

The separator SHALL expose native accessibility semantics including vertical orientation and its current, minimum, and maximum values. Rows SHALL retain the no-row-motion rule; only pane geometry changes during a drag.

#### Scenario: Pointer drag resizes both panes
- **WHEN** the user drags the separator toward the right
- **THEN** the left pane grows, the right pane shrinks, and neither crosses the configured bound

#### Scenario: Keyboard resizes and resets
- **WHEN** the focused separator receives Left, Right, Home, End, or Enter
- **THEN** it adjusts toward the corresponding bound or resets to 50 percent and reports the new accessible value

#### Scenario: Resize never collapses a pane
- **WHEN** pointer movement continues beyond either side of the window
- **THEN** the split clamps at 25 or 75 percent rather than hiding a pane

### Requirement: The split persists without blocking interaction
The desktop SHALL load the split from typed settings before rendering the pane grid and SHALL persist one final value when a pointer or keyboard resize completes. A failed settings write SHALL leave the current process usable and surface the failure; it MUST NOT report persistence success.

#### Scenario: Restart restores the split
- **WHEN** the user completes a resize and restarts Helm with the same settings store
- **THEN** the pane grid restores the persisted percentage

#### Scenario: Persistence failure stays visible
- **WHEN** the settings store rejects a completed resize
- **THEN** the live panes remain usable and the shell shows the actionable settings error

### Requirement: Live pane chrome is accessible and pane-responsive
Pane chrome SHALL preserve existing virtualized list/listbox semantics and use a pane-labelled native sort-button group (`aria-pressed`, key-and-direction accessible names, visible direction, no `aria-sort`), a pane-labelled breadcrumb `nav` with `aria-current="location"`, a pane-labelled search input, one duplicate-suppressing polite match/status live region per pane, failure alerts, visible focus, role-named tokens, and stable hooks. Shared header/row columns and container queries SHALL respond to pane width without row motion.

#### Scenario: Real WebKit exposes exact semantics and focus
- **WHEN** the dedicated product test inspects both panes and drives sort, breadcrumb, Ctrl+F, and Escape
- **THEN** it observes the required native elements/attributes and pane-specific labels, no `aria-sort`, one current crumb, one polite region per pane, focused search after Ctrl+F, and focused row scroller after Escape

#### Scenario: Narrow pane preserves primary actions
- **WHEN** one pane crosses a narrow container threshold
- **THEN** its own chrome adapts without viewport width while sort, breadcrumb, location, and filter remain keyboard reachable

### Requirement: Reference pane chrome adapts at the pane boundary
The redesigned tabs, breadcrumbs, filter and footer SHALL adapt to each pane's rendered width while preserving sort, location, refresh and filter reachability. The per-pane filter SHALL be a compact magnifier on the path strip that expands a field on its own row under that strip; it MUST NOT occupy a permanent share of the breadcrumb line. The existing accessible splitter and persisted 25–75 percent range SHALL remain supported; the document MUST NOT grow wider than the native client viewport.

#### Scenario: Narrow asymmetric split remains usable
- **WHEN** a 1024×768 window is split 25/75 or 75/25
- **THEN** both panes remain inside the viewport and each pane's path, filter, sort and refresh are reachable.

#### Scenario: Long remote path is retained
- **WHEN** the current location is a remote path wider than the pane
- **THEN** the visual path adapts without losing accessible full location or provider/connection identity.

#### Scenario: Filter stays off the breadcrumb line until opened
- **WHEN** a pane's quick filter is idle and empty
- **THEN** the path strip shows a magnifier control and the filter field does not take breadcrumb space
- **WHEN** the user activates that control or the existing quick-filter command
- **THEN** the field appears on the row under the path strip and receives focus

### Requirement: Location menu is availability-honest
Desktop SHALL offer locations through an on-demand, pane-anchored menu opened by a visible per-pane drive-menu button or the `panel.drive_menu` chord, not through an always-on strip. The menu SHALL deduplicate Locations/connections by `location_id`, prefer a mounted Location, and choose action/copy from mounted and `connected` facts rather than availability. Mounted items open; a disconnected unmounted saved SFTP item offers connect. Unknown MUST NOT be labelled offline; deterministic connected/disconnected action state SHALL be labelled separately.

#### Scenario: Drive-menu button opens the menu for its pane
- **WHEN** the user activates a pane's drive-menu button (or Alt+F1/F2 targets the pane)
- **THEN** the locations menu opens anchored to that pane and confirms navigate that pane's active tab

#### Scenario: Connected SFTP appears once
- **WHEN** mounted Location and connected saved connection share `location_id`
- **THEN** one mounted item renders with Available availability and open action

#### Scenario: Disconnected saved SFTP connects without false availability
- **WHEN** a disconnected saved SFTP has no mounted Location
- **THEN** it shows Unknown availability plus separate disconnected/connect action state, never Unavailable/offline

#### Scenario: Unknown network location is not offline
- **WHEN** an OS network Location reports Unknown
- **THEN** the menu communicates unknown availability and retains its mounted open action

### Requirement: Function-key bar is a live, hideable, active-pane surface
Desktop SHALL render a single global function-key bar along the bottom of the
shell that acts on the active pane. The bar SHALL present one accessible button
per command in the ordered roster: `view.open`, `file.edit`, `file.copy`,
`file.move`, `file.mkdir`, `file.trash`, `shell.open_terminal`, `palette.open`.
The visible compact titles SHALL be View, Edit, Copy, Move, New folder, Delete,
Terminal and Commands from a typed presentation map keyed by those command IDs.
Full accessible titles and tooltips SHALL include the live `Query::Commands`
registry title, and key-caps SHALL come only from its current bindings. For trash,
Delete SHALL be preferred when bound; otherwise another actual binding or an
empty cap SHALL be shown. The redesign MUST NOT change or remove F8, Delete,
Alt+F7 or any existing core chord. Find SHALL remain available in the toolbar;
the former bottom menu SHALL relocate to the toolbar's Settings control.
The bar SHALL be hideable
via the persisted `ui.fn_bar_hidden` preference. Every button SHALL dispatch
through the one workspace-wide `CoreCommandGateway`; the bar SHALL hold no
file-panel or registry domain state.

#### Scenario: Buttons carry live titles and key-caps
- **WHEN** the fn-bar renders with the default keymap loaded
- **THEN** each button shows its compact presentation title and a live binding cap, with the full registry title available accessibly; Find remains in the toolbar

#### Scenario: A file-command button acts on the active pane
- **WHEN** the user focuses a pane and clicks the F5 (`file.copy`) button
- **THEN** the `file.copy` command is dispatched through the gateway against that active pane, identical to pressing F5

#### Scenario: Rebound key updates the cap without code change
- **WHEN** the loaded keymap binds a listed command to a different chord
- **THEN** the button's key-cap reflects that live binding rather than a compiled-in default

#### Scenario: Unbound command still renders and dispatches
- **WHEN** a listed command has no binding in the loaded keymap
- **THEN** its button renders the title with an empty key-cap and still dispatches the command by id on click

### Requirement: Function-key bar menu opens routed overlays
The toolbar's labelled Settings control SHALL replace the former fn-bar menu
and expose Open Settings and Keyboard Help in that order through the same
shared overlay routing helper as the command palette. Visible command titles
and shortcut hints SHALL derive from the live registry; absent commands SHALL
be omitted and unbound commands SHALL omit hints. Below these actions the
popover SHALL expose explicit Daylight, Night Helm, System and Dark choices,
followed by More appearance settings. This SHALL replace the menu's theme-cycle
row while keeping `ui.theme_cycle` callable through existing command routes.
The `palette.open` button SHALL continue using the shared overlay helper.

#### Scenario: Menu opens Settings like the palette does
- **WHEN** the user activates Settings and chooses Open Settings
- **THEN** the popover closes and the same Settings overlay opens through the shared route

#### Scenario: Menu opens live Help
- **WHEN** the user chooses Keyboard Help from the toolbar popover
- **THEN** the same Help dialog opens as `ui.help_open` and its title comes from the live registry

#### Scenario: Palette button opens the palette overlay
- **WHEN** the user clicks the Commands (`palette.open`) button
- **THEN** the command palette opens through the shared route rather than bare execution

#### Scenario: Appearance detail preserves the existing settings screen
- **WHEN** More appearance settings is activated
- **THEN** the popover closes and Settings opens directly in Appearance through the shared route

#### Scenario: Theme cycle is still available
- **WHEN** the user invokes `ui.theme_cycle` through the palette or an existing binding
- **THEN** the existing command remains usable despite the explicit choices in the popover

### Requirement: Settings popover supports keyboard and constrained windows
The Settings popover SHALL use labelled nonmodal semantics, buttons and a theme
radiogroup without a modal backdrop. Enter/Space/ArrowDown on the trigger SHALL
open it with focus on its first available action. Tab SHALL traverse controls;
theme arrows SHALL move highlight without persistence, and Enter/Space SHALL
commit the highlighted theme. Escape SHALL close and restore the trigger;
outside click and focus departure SHALL close without stealing the new target's
focus. The labelled trigger and all popover controls SHALL remain reachable with
the function-key bar hidden and in narrow/short windows. The popover SHALL clamp
within 12px viewport margins and scroll internally rather than clipping controls.

#### Scenario: Highlight is not a preference change
- **WHEN** the user moves between theme choices using arrows without activating one
- **THEN** focus styling moves but saved selection, workspace theme and stored value do not change

#### Scenario: Keyboard round trip
- **WHEN** the user opens the popover, tabs through its groups and presses Escape
- **THEN** it closes and focus returns to the Settings trigger without executing a pane command

#### Scenario: Focus leaves the popover
- **WHEN** Tab or pointer activation moves focus outside the popover
- **THEN** the popover closes and focus remains on the newly chosen target

#### Scenario: Narrow and short window remains usable
- **WHEN** the window is narrow or short enough that the popover cannot fit at its preferred size
- **THEN** its bounds stay inside the viewport and every action is reachable through internal scrolling

### Requirement: File rows expose live-registry context actions
The desktop SHALL expose a compact context menu for the file row under the pointer and
for the core cursor through Shift+F10. The menu MUST use an ordered desktop-owned roster
of existing row-action command ids while deriving each visible title and shortcut hint
from the current `Query::Commands` result. Missing registry commands MUST be omitted;
unbound commands SHALL remain visible without a shortcut hint.

#### Scenario: Pointer opens actions for its row
- **WHEN** the user right-clicks a file row that is not the current cursor
- **THEN** that row becomes the core cursor before the context menu opens
- **AND** the menu presents the registered common actions for that row

#### Scenario: Rebinding changes the menu hint
- **WHEN** a roster command has been rebound in the active keymap
- **THEN** the context menu displays the current registry binding rather than a hardcoded shortcut

#### Scenario: Missing and unbound commands degrade honestly
- **WHEN** a roster command is absent or has no active binding
- **THEN** an absent command is omitted and an unbound command is shown without a shortcut hint

### Requirement: Context menu interaction matches desktop menu conventions
The file context menu SHALL remain within the viewport, SHALL NOT be clipped by the file
scroller, and MUST support pointer activation plus Arrow Up/Down, Home/End, Enter/Space,
Escape, and Shift+F10. It MUST expose menu/menuitem semantics, close on activation,
outside pointer press, focus departure, scroll, or pane/tab change, and return focus to
the originating file list when dismissed by keyboard.

#### Scenario: Keyboard menu round trip
- **WHEN** focus is on a file list and the user presses Shift+F10, moves with arrow keys, and presses Escape
- **THEN** the menu opens at the core cursor, exposes menu semantics, wraps focus among actions, closes, and restores focus to that file list

#### Scenario: Edge opening stays visible
- **WHEN** the user opens the menu on a row near any viewport edge
- **THEN** the entire measured menu is positioned inside the viewport inset

### Requirement: Keyboard Help projects the complete live keymap
The desktop SHALL render a dedicated read-only Keyboard Help dialog from a fresh full `Query::Commands` result on every open. It MUST show every command's live title, stable id, category, and every active binding; commands with no binding SHALL remain visible as `Unbound`. It MUST NOT execute commands or contain a separately authored command/binding catalog.

#### Scenario: Every registered command is represented
- **WHEN** Help opens with the active registry loaded
- **THEN** its command id set equals the registry's command id set and every row displays the current bindings or `Unbound`

#### Scenario: Reopened Help reflects a real rebind
- **WHEN** the user changes a binding through the Config UI, closes it, and reopens Help
- **THEN** Help displays the new chord and no longer teaches the displaced mapping

### Requirement: Help search matches what the reference displays
The Help search SHALL apply case-insensitive, trimmed, all-token matching across command title, id, category, and every current binding. An empty query SHALL show all commands in deterministic registry order within stable category groups. The dialog SHALL expose a labelled search field, polite result count, semantic group/list structure, explicit loading/error/no-results states, and an always-reachable Close control.

#### Scenario: A live chord finds its command
- **WHEN** the user searches for `F5` or an alternate chord such as `Ctrl+PgUp`
- **THEN** Help shows each command carrying that live binding even though bindings are not part of core's title/id fuzzy query

#### Scenario: Multiple tokens narrow across fields
- **WHEN** the user enters multiple tokens that occur across a command's title, id, category, or bindings
- **THEN** the command remains only when every token matches at least one displayed field

#### Scenario: No matches remain operable
- **WHEN** no command matches the search
- **THEN** Help announces zero results and the user can still clear search or close the dialog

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

### Requirement: Location menu exposes manual network setup

The pane-anchored Locations menu SHALL include a visible, keyboard-reachable **Connect to server** action. Activating it SHALL close the menu, open the unified
SFTP/SMB dialog, and MUST NOT navigate either pane or start discovery.

#### Scenario: Add action opens setup without pane movement
- **WHEN** the user activates **Connect to server** from either pane's Locations menu
- **THEN** the menu closes, the unified dialog opens, and both pane paths remain unchanged

#### Scenario: Add action is reachable after list rows
- **WHEN** a keyboard user tabs through an open Locations menu
- **THEN** the native **Connect to server** button is reachable without entering the location rows

