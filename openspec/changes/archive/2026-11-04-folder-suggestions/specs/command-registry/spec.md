## ADDED Requirements

### Requirement: Suggestion commands are discoverable and unbound
The registry SHALL expose a Forget suggested folder command (path argument, optional exclude flag) and a Clear folder suggestions command. Their IDs and argument schemas SHALL be frozen with catalog snapshots before frontend wiring, following the prefix and category convention that 8b froze for its recent-folder commands. Neither command SHALL have a default key binding, and no global chord SHALL be reserved for them. Availability metadata SHALL report them unavailable, with a reason, when suggestions are effectively disabled or the store is inactive. The command palette and Keyboard Help SHALL find them under wording that includes suggested, frequent, recent, history and forget. Every frontend and helm-cli SHALL execute them through the shared dispatch path.

#### Scenario: Commands exist without bindings
- **WHEN** the command catalog is listed
- **THEN** both suggestion commands appear with their frozen IDs and schemas, and no default binding

#### Scenario: Disabled suggestions explain unavailability
- **WHEN** suggestions are turned off and the palette is searched for `forget`
- **THEN** the Forget suggested folder command is listed as unavailable with the reason that suggestions are off

#### Scenario: Keymap audit stays clean
- **WHEN** the default keymap conflict audit runs
- **THEN** no new default chord or conflict is introduced by this change
