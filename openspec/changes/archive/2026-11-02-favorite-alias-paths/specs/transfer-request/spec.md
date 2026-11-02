## ADDED Requirements

### Requirement: The destination field accepts alias paths
The transfer destination field SHALL classify its text through the shared explicit-path parser and SHALL accept alias paths. Before confirmation it SHALL show the resolved destination next to the interpretation it will apply. A bare alias, with or without a trailing separator, SHALL always be a destination directory and SHALL NOT be read as a new name for a single item, even when that folder no longer exists. For `@alias/rest` the ordinary interpretation rule SHALL apply to the resolved path. While the text is `@` followed by an incomplete alias, the field SHALL offer bounded alias-name completion in place of favorite text suggestions. It SHALL NOT offer child-folder completion. A remote alias SHALL be usable only when its saved connection is connected, under the same availability rule as favorite destination suggestions. Otherwise it SHALL be refused with the typed reason, and no connection SHALL start.

#### Scenario: Bare alias never renames
- **WHEN** one file is selected and the destination is `@archive`
- **THEN** the dialog states that the file is copied into the archive favorite's folder under its own name

#### Scenario: Sub-path can still rename
- **WHEN** one file is selected, the destination is `@archive/2026/report-v2.docx`, and `2026` exists in the archive folder
- **THEN** the dialog shows the resolved path and states that the file is copied into `2026` as `report-v2.docx`

#### Scenario: Disconnected remote alias is refused without connecting
- **WHEN** the destination is `@server/in` and that saved connection is disconnected
- **THEN** confirmation is refused with the typed not-connected reason, the field stays editable, and no connection attempt starts

### Requirement: A confirmed alias destination is the one displayed
Confirming a transfer whose destination text is an alias path SHALL submit exactly one job carrying the resolved typed destination that the dialog displayed. If the alias resolves differently at confirmation, or no longer resolves, confirmation SHALL be refused with a typed stale-resolution or alias error. The dialog SHALL then show the new resolution with the field editable, and no job SHALL exist until the user confirms again. An unknown, unavailable or invalid alias SHALL be refused before any job exists, and the field SHALL stay editable.

#### Scenario: Re-pointed alias blocks confirmation
- **WHEN** the dialog shows `@archive` as `/data/archive`, the favorite is changed to `/data/archive-2026`, and the user confirms
- **THEN** no job is submitted, the dialog shows `/data/archive-2026`, and a second confirmation submits one job to that folder

#### Scenario: Unknown alias creates nothing
- **WHEN** the destination is `@nosuch` and the user confirms
- **THEN** the unknown-alias error is shown, no job or queue entry exists, and nothing is written
