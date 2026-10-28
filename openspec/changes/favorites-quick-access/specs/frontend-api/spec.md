## ADDED Requirements

### Requirement: The quick-menu view is a typed bounded observation
The API SHALL expose the quick-menu view for an explicitly captured pane/tab. Its result SHALL contain the store revision, ordered typed sections (Ungrouped favorites, named group, Recent, Suggested), rows with stable result identity, favorite ID where applicable, label, display path, source, optional slot digit and the live chords bound to that favorite, the complete slot map, favorites total/shown/omitted counts, and a store state of loaded, empty or unavailable with its diagnostic. The result SHALL never exceed 12 favorite rows, 5 recent rows and 5 suggested rows. The observation SHALL require a live workspace and return typed `NoWorkspace` otherwise. A stale or closed captured tab SHALL return the typed stale-target result used by folder activation.

#### Scenario: Unavailable store still returns recents
- **WHEN** the favorites store failed to load and session recents exist
- **THEN** the quick-menu result reports the unavailable state with its diagnostic, contains no favorite rows, and still returns the Recent section

#### Scenario: Workspace is required
- **WHEN** the quick-menu view is queried without a workspace
- **THEN** dispatch returns typed `NoWorkspace`

### Requirement: Pane chrome observations carry the saved-folder state
Pane chrome observations SHALL include an optional saved-folder field for the active tab: none, saved (first matching favorite ID, label, optional group name, count of further matches), or unavailable. The field SHALL be additive and absent-means-none for older readers. Changes to favorites or navigation SHALL be observable through the existing pane invalidation events without per-query store reads.

#### Scenario: CLI observes the saved state
- **WHEN** helm-cli navigates the left pane to a saved folder and queries its pane chrome
- **THEN** the record carries the favorite's ID and label, and navigating elsewhere yields none

### Requirement: Rebinding and command listings carry binding arguments
`RebindKey` SHALL accept an optional `args` value; an omitted value SHALL keep the existing argument-free behavior and wire compatibility. `Query::Commands` SHALL keep its chord list unchanged and SHALL add, per chord, the binding's arguments and, for favorite bindings, a resolved target of label and ID, missing, needs-repair or unavailable. `KeymapRebound` SHALL additively report displaced commands with their arguments and resolved targets. A read-only binding preview query SHALL return the conflict audit for a chord and proposed binding without writing anything. Schema snapshots, generated desktop types and the API version narrative SHALL be updated together.

`Execute` SHALL additionally accept an optional `binding_chord` for the actual resolved key sequence, defaulting to none for old requests. Core SHALL normalize this diagnostic origin with its chord grammar and preserve the underlying typed error kind and favorite ID while naming the triggering chord. Origin SHALL NOT cause command/target re-resolution or a second active-pane capture and SHALL NOT authorize binding writes. Ordinary API or palette execution SHALL NOT invent a chord origin. Runtime bound-chord fields SHALL live on observed `HotlistEntry`, `FolderSearchRow` and quick-menu rows, leaving persisted `FavoriteRecord` and store schema unchanged.

#### Scenario: Old rebind requests still work
- **WHEN** a client sends `RebindKey` with only `chord` and `command`
- **THEN** it deserializes and behaves exactly as before this change

#### Scenario: Listing distinguishes the picker chord from favorite chords
- **WHEN** `Ctrl+D` opens the picker and `Alt+Shift+1` is bound to favorite `Helm`
- **THEN** the `hotlist.go` entry lists both chords, with no arguments for `Ctrl+D` and `Helm`'s ID and label for `Alt+Shift+1`

#### Scenario: Preview never writes
- **WHEN** a binding preview is requested for an occupied chord
- **THEN** the displaced bindings are returned and the user overrides file and composed keymap are unchanged
