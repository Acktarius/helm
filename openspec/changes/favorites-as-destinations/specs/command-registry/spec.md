## ADDED Requirements

### Requirement: Picker transfer actions use scoped bindings
Copy selection here and Move selection here SHALL be picker-scoped actions described by shared scoped binding metadata. Their default bindings SHALL be F5 and F6, and those bindings SHALL apply only while the Favorites & folders picker owns input. Global F5/F6 SHALL keep their Copy and Move meaning, and no new global chord SHALL be reserved.

Everywhere the actions appear, the hints SHALL show the live scoped bindings: in the picker's Open menu, in Keyboard Help and in the terminal picker. User rebinding SHALL be reflected in those hints. The bindings SHALL pass the shared keymap conflict audit. The visible menu actions SHALL remain available whatever the bindings are.

#### Scenario: F5 inside the picker copies to the highlighted result
- **WHEN** the picker is open with a folder result highlighted and the user presses F5
- **THEN** a transfer request opens for the invoking pane's chosen set with that result as its destination, and no job exists

#### Scenario: Closed picker leaves global F5 unchanged
- **WHEN** the picker is closed and the user presses F5
- **THEN** the ordinary copy transfer request opens, prefilled from the inactive pane

#### Scenario: A rebound action is discoverable
- **WHEN** the user rebinds the picker's Copy selection here action
- **THEN** the Open menu, Keyboard Help and the terminal picker hints show the new binding, and F5 no longer triggers it inside the picker
