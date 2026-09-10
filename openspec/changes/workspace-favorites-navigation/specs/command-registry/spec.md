## ADDED Requirements

### Requirement: Favorite and folder actions use the shared command catalog
The registry SHALL retain `hotlist.add` and `hotlist.go` and expose typed favorite edit/remove/reorder/group management/Undo, recent-clear and folder-open actions. New command IDs and argument schemas SHALL be frozen with catalog snapshots before frontend wiring. Capability/availability metadata SHALL identify unsupported current routes, missing stores, unresolved targets and stale mutations. All frontends and CLI SHALL execute these actions through their shared dispatch path; labels SHALL be discoverable using favorites, bookmarks, hotlist and folder-navigation wording.

#### Scenario: Every editor operation is headless
- **WHEN** CLI dispatches save/edit/reorder/group/remove/Undo through the registry
- **THEN** subsequent core queries and a fresh store load show the corresponding metadata effect without requiring a desktop component

#### Scenario: Virtual route reports unavailable saving
- **WHEN** the current route has no supported durable folder target
- **THEN** registry availability explains why Add current is unavailable and execution cannot save an unrelated hidden path

### Requirement: Picker shortcuts preserve the global navigation keymap
Ctrl+D SHALL retain the default hotlist picker entry; existing path entry, Alt+Down history and Alt+F1/F2 Locations SHALL remain unchanged. Picker action hints SHALL derive from shared scoped bindings. Optional Alt+1…9 assignments SHALL identify fixed favorite IDs, remain stable across filters/reorders and reserve no global chords. Proposed Ctrl+Enter/Alt+Enter target actions SHALL undergo native conflict checks and retain visible Open-menu alternatives. User rebinding SHALL be reflected in hints and help.

#### Scenario: Filtering does not retarget a quick key
- **WHEN** Alt+2 is assigned to one favorite and the user filters or reorders the collection
- **THEN** that scoped key still targets the assigned favorite ID rather than the second result

#### Scenario: Workspace shortcut is not stolen globally
- **WHEN** the picker is closed
- **THEN** its scoped target/quick-key handlers do not intercept global workspace bindings

#### Scenario: Rebound entry is discoverable
- **WHEN** the user rebinds the hotlist entry command
- **THEN** the toolbar tooltip, command catalog and keyboard help show its actual binding
