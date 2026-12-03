## ADDED Requirements

### Requirement: Connect to Server offers rclone remotes
The desktop Connect to Server form SHALL offer a "Cloud storage (rclone)" choice. With that choice it SHALL list the remotes core reports from the user's rclone configuration and accept an optional folder inside the remote. Save and connect SHALL go through the same core commands and attempt lifecycle as other kinds. When cloud access is off, rclone is missing or too old, or the configuration is locked, the form SHALL show the typed reason in plain words with its fix and an action: "Turn on cloud storage" opens the setting, and "Unlock" asks for the configuration password with an optional "Remember in system keychain" consent. The form SHALL NOT offer to create or authorise remotes. It SHALL say that remotes are added with `rclone config` and link to the user guide.

#### Scenario: Connect a listed remote
- **WHEN** cloud access is on and the user picks remote `media`, enters `/Photos` and connects
- **THEN** core receives one rclone connect attempt for `media` with root `/Photos` and the pane opens the new Location

#### Scenario: Cloud access off explains itself
- **WHEN** the user picks "Cloud storage (rclone)" while `cloud.rclone` is off
- **THEN** the form explains that cloud storage uses the user's rclone program and is off, and offers "Turn on cloud storage" without starting any process
