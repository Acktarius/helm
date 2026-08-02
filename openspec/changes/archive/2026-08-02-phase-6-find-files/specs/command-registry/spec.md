## ADDED Requirements

### Requirement: Find commands are registered
The command registry SHALL register stable ids `find.start`, `find.cancel`,
`find.jump`, and `find.feed_to_listbox` with human-readable titles suitable for
palette search (including “Find files” wording), categories, and typed argument
schemas. These commands MUST be enumerable and fuzzy-matchable like other
registry entries.

#### Scenario: find.start is registered
- **WHEN** the registry is enumerated
- **THEN** it includes `find.start` with a title referencing find files

#### Scenario: Fuzzy finds find files
- **WHEN** the registry fuzzy matcher is queried with a subsequence of the find
  files title
- **THEN** `find.start` appears in the ranked results
