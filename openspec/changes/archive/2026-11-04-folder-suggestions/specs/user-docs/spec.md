## ADDED Requirements

### Requirement: User docs explain folder suggestions and their privacy
The user guide SHALL explain the following about Suggested folders:

- what is learned: local folders only, with a decayed visit count and a last-visit date, and no times, files or visit history;
- where the file lives on each platform, and its override variable;
- the built-in exclusions (temp, trash, Helm's data folder, remote and virtual routes, unknown volumes) and the network and removable defaults;
- how to write exclusion patterns;
- how to Forget, Never suggest, Clear all and turn suggestions off, and that turning off deletes the file and its backups;
- that suggestions are never exported, imported, synced or stored with favorites, and never reorder favorites;
- that the default depends on the recorded measurement gate.

The guide SHALL state that the opt-in `HELM_SUGGESTIONS_TRACE` measurement trace records folder paths and must not be shared. `docs/running-helm.md` SHALL document the helm-cli suggestions commands, the store flags and the environment variables. The TC migration guide SHALL list Suggested folders as a Helm-specific addition that leaves the hotlist's saved order untouched. The config examples SHALL show every new setting with its default.

#### Scenario: A privacy question is answerable from the guide
- **WHEN** a reader asks what Helm stores about visited folders and how to erase it
- **THEN** the user guide section answers with the exact fields, file location, exclusions, and the Forget, Clear and turn-off steps

#### Scenario: Examples match the loaders
- **WHEN** the checked settings example and the folder-suggestions example are loaded by the production parsers
- **THEN** both succeed and show the documented defaults and schema
