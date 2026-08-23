## MODIFIED Requirements

### Requirement: Tabs are activatable
The workspace SHALL provide commands that activate the next and previous tab within the active column, wrapping at the ends, and a command that activates a specific opaque tab id in whichever column owns it. Direct activation SHALL make the owning column the active side in the same command. Opening and closing tabs without being able to switch between them leaves the tab strip unusable.

An unknown explicit id MUST return a typed error without changing either column or active side. Activating the already-active tab SHALL succeed without disturbing tab state.

#### Scenario: Next tab advances and wraps
- **WHEN** the next-tab command runs with the last tab active
- **THEN** the first tab in that column becomes active

#### Scenario: Switching tabs does not disturb the other column
- **WHEN** the active column's tab is switched
- **THEN** the other column's active tab is unchanged

#### Scenario: Activate a background tab by id
- **WHEN** direct activation names a background tab in the inactive column
- **THEN** that tab and its owning column become active, while every tab's path, cursor, and selection remain unchanged

#### Scenario: Unknown tab activation is non-destructive
- **WHEN** direct activation names an id no column owns
- **THEN** a typed unknown-tab error is returned and active side and tabs remain unchanged
