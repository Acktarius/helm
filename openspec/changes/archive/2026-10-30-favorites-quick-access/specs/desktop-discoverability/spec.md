## ADDED Requirements

### Requirement: The pane star entrance shows the saved-folder state without changing its action
When core reports that a pane's current folder is saved, the pane's existing star-and-chevron entrance from 8b SHALL present a filled star followed by the first matching favorite's label, truncated with an ellipsis at 12rem. When the folder is not saved, the entrance SHALL present its unsaved state.

The entrance's action SHALL be identical in every state. Click, Enter and Space SHALL always open the Favorites picker for that pane with the picker's normal initial selection. The entrance SHALL never save, remove, edit or toggle a favorite, and SHALL add no focus stop.

Its accessible name SHALL keep "Favorites for left pane" or "Favorites for right pane", followed by the state, for example "current folder saved as Helm". Its tooltip SHALL give the full label and group, plus up to 3 further matching labels and a count of any others.

Below the pane's narrow container threshold (30rem), the label SHALL hide and the filled star SHALL remain. The unavailable state SHALL show no saved claim. The entrance SHALL update on navigation and store revisions without animation, and SHALL NOT reduce the reachability of the breadcrumb, filter, sort or location controls.

#### Scenario: Saved folder shows its label and still opens the list
- **WHEN** the left pane shows a folder saved as `Helm` and the user clicks the left pane's star entrance
- **THEN** the entrance shows a filled star with `Helm`, the picker opens for the left pane, and no favorite is added, removed or edited

#### Scenario: Unsaved folder shows no saved claim
- **WHEN** the right pane navigates from a saved folder to an unsaved one
- **THEN** the right entrance returns to its unsaved presentation and its accessible name no longer claims a saved folder

#### Scenario: Narrow pane keeps the state without the label
- **WHEN** a 25/75 split at 1024×768 makes the left pane narrower than its container threshold
- **THEN** the left entrance shows only the filled star, its accessible name still states the saved label, and breadcrumbs and filter remain reachable

### Requirement: Keyboard Help shows which favorite each favorite chord opens
Keyboard Help SHALL keep one row per registered command. The Go to Favorite row SHALL list its argument-free chords first, then each favorite chord with its favorite label, in chord order. Up to 8 favorite chords SHALL appear inline, and any remainder SHALL appear in the row's Details disclosure. Missing and unavailable targets SHALL be labeled as such. Help search SHALL match favorite labels of bound chords. Help SHALL remain read-only.

#### Scenario: Help teaches a favorite chord
- **WHEN** `Alt+Shift+H` is bound to favorite `Helm` and the user searches Help for `helm`
- **THEN** the Go to Favorite row is shown with `Ctrl+D` and `Alt+Shift+H → Helm`

#### Scenario: Missing target is not presented as working
- **WHEN** the favorite behind `Alt+Shift+H` has been removed and Help is reopened
- **THEN** that chord is labeled as pointing to a missing favorite
