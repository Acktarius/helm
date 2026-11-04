## ADDED Requirements

### Requirement: The Favorites & folders picker presents Suggested destinations
When the core query returns Suggested results, the desktop picker SHALL render a "Suggested" section in the empty All view between Favorites and Recent. It SHALL show a Suggested filter beside the existing filters, and a Suggested badge on merged search results. Suggested rows SHALL use the existing two-line label and path layout with a distinct suggestion glyph. Each row's accessible name SHALL include "Suggested", the folder name and the full path. The picker SHALL NOT show scores or visit counts in rows. The section header SHALL offer an accessible "Why suggested?" affordance explaining local learning, which opens the suggestion settings. When suggestions are disabled, inactive or empty, the picker SHALL show no Suggested section, filter or empty placeholder. Suggested rows SHALL never appear inside, or reorder, the Favorites section.

#### Scenario: Suggested section appears in order
- **WHEN** the picker opens with favorites, suggestions and recents available
- **THEN** Favorites, Suggested and Recent sections appear in that order, and the first eligible result is highlighted as before

#### Scenario: Disabled suggestions leave no trace
- **WHEN** suggestions are turned off and the picker opens
- **THEN** no Suggested section, filter chip or badge is rendered

#### Scenario: Screen reader hears the source
- **WHEN** keyboard selection moves onto a Suggested row
- **THEN** the announced name includes "Suggested", the folder name and its full path

### Requirement: Suggested rows offer Forget, Never suggest and Add to favorites
Suggested rows SHALL offer "Forget suggestion", "Never suggest this folder" and "Add to favorites" through the picker's per-row action menu, reachable by pointer and by the keyboard menu key or Shift+F10. These actions SHALL be picker-scoped and SHALL reserve no global chord; Shift+Delete SHALL NOT be used. Forget SHALL remove the row after a successful outcome, show a transient confirmation, and follow the existing rule that a removed selection disables Enter until the user deliberately selects again. "Add to favorites" SHALL save that explicit folder through the shared favorites command, after which the row appears as a favorite rather than as Suggested. Failures SHALL be shown on the row without removing it. When activation of a Suggested-only folder fails because it is missing, the failure state SHALL offer Forget.

#### Scenario: Keyboard forget keeps Enter safe
- **WHEN** the user opens a Suggested row's action menu with the keyboard and chooses Forget suggestion
- **THEN** the row disappears, the confirmation is announced, and Enter does nothing until another row is deliberately selected

#### Scenario: Promote to favorite
- **WHEN** Add to favorites is chosen on a Suggested row
- **THEN** a favorite for that exact folder is saved, the row appears as a favorite at the end of the saved order, and it is no longer shown in Suggested

#### Scenario: Forget failure keeps the row
- **WHEN** Forget returns a busy or I/O error
- **THEN** the row remains, the error is shown on it, and no success confirmation appears
