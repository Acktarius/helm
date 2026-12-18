## MODIFIED Requirements

### Requirement: Locations is a compact known-place switcher
Desktop SHALL keep Alt+F1/F2 targeting their corresponding panes, group device, saved network and session locations by endpoint, and provide Browse network, Connect and saved management. The field SHALL accept explicit addresses and retain keyboard selection. Search SHALL disclose its retained bounds.

#### Scenario: Open a known location
- **WHEN** Enter selects a mounted row in the right switcher
- **THEN** the exact location opens only in the right target tab

#### Scenario: Switch to exploration
- **WHEN** Browse network is selected
- **THEN** the invoking pane's active tab navigates to the Network view like any other location (no tab is added, history Back returns to the previous folder) while its other tabs and the opposite pane remain unchanged

### Requirement: Network routes use one browsing composition and typed actions
Desktop SHALL present saved locations and nearby servers in one pane with a shared search and address field, one nearby entry per exact server host, and access to each distinct service. SMB servers SHALL list shares before alternative services, with Back, Refresh, sign-in and manual entry. Unsupported services SHALL explain their limitations and multiple mounts SHALL require a choice.

#### Scenario: Server with two mounts
- **WHEN** a share has desktop-session and system mount instances
- **THEN** Open asks which instance and displays mount details without arbitrary ID-only labels

#### Scenario: Unsupported service
- **WHEN** Nearby contains unsupported NFS or AFP
- **THEN** their capability reasons are shown without pretending Helm can connect directly

#### Scenario: Stable keyboard focus
- **WHEN** refresh changes state or a row menu closes
- **THEN** focus returns by stable row ID and an in-progress pointer action cannot activate another endpoint

#### Scenario: Network list visual hierarchy across themes
- **WHEN** a Network or Server route is displayed in a light or dark theme
- **THEN** bold place names, supporting addresses, distinct share and server icons and text states follow the approved network prototype in both themes
- **AND** endpoint rows provide room for the name and address, actions stay aligned, and the location count rests at the pane bottom when the list fits

#### Scenario: Row actions escape table clipping
- **WHEN** Actions is opened for a network endpoint or server share
- **THEN** its popup renders outside the table’s clipping area, stays within the window, and every item remains visible and clickable
- **AND** arrow keys navigate menu actions, disabled actions explain their reason, Escape returns focus to the originating row, and scrolling or clicking elsewhere dismisses the popup

## ADDED Requirements

### Requirement: Adaptive connection entry
Desktop SHALL distinguish explicit share addresses, server-only paths, and ambiguous names before dispatch. Saving a location, enabling startup connection and storing sign-in details SHALL be independent decisions.

#### Scenario: Bare host
- **WHEN** a user enters an ambiguous server name
- **THEN** Helm offers Windows shares and SFTP without sending credentials or silently probing either service

#### Scenario: Save a shortcut
- **WHEN** the user saves a location
- **THEN** the shortcut is available in Locations without automatically enabling startup or password storage
