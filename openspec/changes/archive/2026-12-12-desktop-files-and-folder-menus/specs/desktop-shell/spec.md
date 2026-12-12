## MODIFIED Requirements

### Requirement: Main workspace frame matches the approved reference
The desktop SHALL reproduce the app-owned toolbar, pane frame, activity strip and shortcut bar from the approved images under the visual contract. Toolbar groups SHALL expose back/forward/up, Files, Locations, Favorites, Quick view, Find files, Tools and Settings using existing commands and overlay routes. New folder SHALL remain on F7 and in Files without a standalone toolbar button. OS window decorations SHALL remain native; prototype captions and painted window controls MUST NOT ship.

#### Scenario: Both canonical workspace themes match
- **WHEN** the fixture opens in Daylight or Night at the reference frame
- **THEN** every app-owned region passes visual comparison and contains working controls rather than screenshot artwork.

#### Scenario: Toolbar action follows active context
- **WHEN** the right pane is focused and Add current is confirmed in the Favorites picker opened from the toolbar
- **THEN** the right pane's folder is saved through the existing gateway, and choosing that entry from the toolbar's Favorites with the left pane focused opens it in the left pane.

#### Scenario: Overlay entries remain available without the bottom bar
- **WHEN** fn_bar_hidden is true
- **THEN** toolbar Settings, Help/Themes menu and Find remain reachable and open through the shared overlay helper.

#### Scenario: Files commands act on the active pane
- **WHEN** a user opens Files with the keyboard or pointer
- **THEN** grouped creation, archive, transfer and information commands show live shortcuts and use the existing command routes for the active pane

#### Scenario: Junctions require an explicit choice
- **WHEN** a Windows user chooses New junction in Files
- **THEN** the link dialog starts on Junction, shows the other pane as destination and prevents submission when that kind is unavailable
