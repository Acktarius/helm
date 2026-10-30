## ADDED Requirements

### Requirement: Toolbar Favorites is a split button that preserves the approved toolbar
The toolbar Favorites control SHALL consist of two adjacent native buttons inside a group named Favorites.

The body SHALL show the star icon and the word Favorites. It SHALL dispatch `hotlist.go` without arguments through the existing gateway, opening the full picker for the active pane. It SHALL keep the test hook `toolbar-hotlist-go` and the accessible name and tooltip "Favorites" with the live argument-free binding.

The chevron SHALL show the existing caret. It SHALL open the quick menu for the active pane captured at invocation. It SHALL carry the test hook `toolbar-hotlist-quick-menu`, the accessible name and tooltip "Favorites menu", `aria-haspopup="menu"`, `aria-expanded` and `aria-controls`, and a hit target of at least 24×24 CSS pixels.

At rest, the control SHALL paint the same glyphs at the same positions and the same measured width as the single labelled button it replaces, with no divider, in both themes. Each half SHALL show its own hover, focus-visible and expanded state.

In the narrowest toolbar stage, the decorative chevrons SHALL hide as before, but the Favorites chevron SHALL remain drawn and operable. The toolbar SHALL remain non-wrapping and within its breakpoints under the width model.

#### Scenario: Body still opens the picker
- **WHEN** the user clicks the Favorites word or presses Enter on the body while the right pane is active
- **THEN** the full picker opens for the right pane and no quick menu is shown

#### Scenario: Chevron opens the quick menu by keyboard
- **WHEN** focus is on the chevron and the user presses Enter, Space or ArrowDown
- **THEN** the quick menu opens, focus moves to its first item and the chevron reports `aria-expanded="true"`; ArrowUp opens it with focus on the last item

#### Scenario: Rest state matches the approved toolbar region
- **WHEN** the toolbar region is compared at rest in Daylight and Night against the approved reference under the `toolbar:chevron` correction
- **THEN** the Favorites control's glyphs, geometry and measured width match the pre-change capture

#### Scenario: Narrowest stage keeps the quick menu reachable
- **WHEN** the window is narrower than the chevron-hiding breakpoint
- **THEN** the Locations, Quick view, Find files and Settings chevrons are hidden, the Favorites chevron is visible and opens the quick menu, and the toolbar does not overflow

#### Scenario: Chords do not leak from the toolbar
- **WHEN** the chevron or an open quick menu handles ArrowDown, Enter or a digit
- **THEN** the key is not fed to the workspace keymap and no cursor or file command runs
