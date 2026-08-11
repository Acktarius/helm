## ADDED Requirements

### Requirement: One workspace-wide gateway exclusively owns product command dispatch
The desktop SHALL define exactly one workspace-wide `CoreCommandGateway` as the mandatory entry for every product core `Command` and registered `Execute` dispatch. Components and helpers SHALL NOT call the bridge command-dispatch adapter directly. A structural guard and maintained call-site inventory SHALL permit only the gateway adapter to reach bridge command dispatch and SHALL cover keyboard and confirmation follow-ups; tab-strip activate/close; pane switch and row pointer/double-click plans; palette; location/navigation/history, hotlist, viewer, find, multi-rename, connections, settings/keymap/appearance, and intro overlays; queue/job submission; shipped autoruns; and pane chrome. Queries MAY run outside the gateway but SHALL NOT dispatch commands.

Each one-off command SHALL occupy one exclusive gateway queue unit. Each addressed chrome action SHALL occupy one atomic exclusive unit spanning activation of its opaque tab, confirmation refresh, cancellation check, active-context mutation, and chrome/window refetch. No standalone command, including a context changer, MAY interleave within that unit. Per-pane latest-intent tokens SHALL serve only coalescing and stale-presentation rejection, and no addressed core mutation command SHALL be added.

#### Scenario: Standalone context changers cannot redirect addressed chrome
- **WHEN** an atomic header or filter action overlaps standalone `tab.activate`, active `tab.close` with replacement, `panel.switch`, a location/navigation/overlay action, or a keyboard/palette context changer
- **THEN** the gateway serializes the complete units, tests assert the final core state of both involved tabs, and the dispatch trace contains no interleaving inside the addressed unit

#### Scenario: Dispatch-site classification is exhaustive and guarded
- **WHEN** the desktop command call-site inventory and structural boundary test run
- **THEN** every shipped product `Command`/registered `Execute` site belongs to the single gateway, every inventoried context-changing class has a representative adversarial overlap test, and only the gateway adapter can reach bridge command dispatch

#### Scenario: Superseded same-tab filter is cancelled before mutation
- **WHEN** rapid filter intents for one tab queue before dispatch
- **THEN** cancellation is checked inside the atomic unit before mutation, so only the latest pattern reaches core and only its refetch renders

### Requirement: Keyboard routing respects editable targets
Global desktop chord routing SHALL ignore editable targets, while Ctrl+F dispatched as `ui.quick_filter_open` SHALL focus the active pane's labelled quick-filter input and that input SHALL own Escape behavior.

#### Scenario: Typing in filter does not dispatch global chords
- **WHEN** a key event originates from the quick-filter input or another editable target
- **THEN** normal text editing proceeds without global chord dispatch
