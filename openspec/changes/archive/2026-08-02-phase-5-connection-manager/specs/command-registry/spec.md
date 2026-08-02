## ADDED Requirements

### Requirement: Saved-connection commands are registered
The command registry SHALL register stable ids `connections.list`,
`connections.save`, `connections.delete`, and `connections.connect` with
human-readable titles suitable for palette search (including connect-by-nickname
wording), categories, and typed argument schemas. These commands MUST be
enumerable and fuzzy-matchable like other registry entries.

#### Scenario: connections.connect is registered
- **WHEN** the registry is enumerated
- **THEN** it includes `connections.connect` with a title referencing saved
  location or nickname connect

#### Scenario: Fuzzy finds connect saved
- **WHEN** the registry fuzzy matcher is queried with a subsequence of the
  connect-saved title
- **THEN** `connections.connect` appears in the ranked results
