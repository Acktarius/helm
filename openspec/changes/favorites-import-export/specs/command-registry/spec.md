## ADDED Requirements

### Requirement: Favorites import and export are unbound shared commands
The registry SHALL register favorites import preview, import apply, import cancel and export commands. Their argument schemas SHALL be frozen with catalog snapshots before frontend wiring. The commands SHALL be found by searching favorites, bookmarks, hotlist, import, export, Total Commander, Double Commander and Quick Access wording. They SHALL have no default key binding and reserve no chord. Availability metadata SHALL report a missing or unreadable store, a source unavailable on the running platform, and an apply with no ready preview. All frontends and the CLI SHALL run these commands through shared dispatch. Undo of an import SHALL use the favorites Undo command.

#### Scenario: Import is discoverable but unbound
- **WHEN** the command catalog is searched for `total commander`
- **THEN** the import preview command appears with its title and no key binding, and the default keymap snapshot is unchanged

#### Scenario: Platform-specific source is not offered as available
- **WHEN** availability for an Explorer Quick Access preview is queried on Linux
- **THEN** the registry reports it unavailable with a platform reason, and dispatching it returns the same typed result
