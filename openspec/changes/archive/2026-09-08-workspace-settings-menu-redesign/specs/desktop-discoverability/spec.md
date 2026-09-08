## MODIFIED Requirements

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

## ADDED Requirements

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
