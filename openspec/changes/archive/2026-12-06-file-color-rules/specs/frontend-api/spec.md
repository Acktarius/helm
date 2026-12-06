## ADDED Requirements

### Requirement: Window rows carry a semantic file colour
`Row` SHALL carry an optional `file_color { slot, rule_id }`. `slot` SHALL be one of the `FileColorSlot` values `red`, `orange`, `yellow`, `green`, `teal`, `blue`, `purple`, `pink`, `muted`, and the wire MUST NOT carry raw colour values. `WindowResult` SHALL carry an optional `file_colors_recheck_at` in Unix seconds. Both fields SHALL be omitted when absent, so an older consumer that ignores them keeps its current behaviour. Find-results windows SHALL carry the same decoration for their rows. The parent entry SHALL never carry a file colour.

#### Scenario: Matching row reports its slot and rule
- **WHEN** a rule `archives` with slot `orange` matches `a.zip` and a window covering it is requested
- **THEN** that row carries `file_color = { slot: "orange", rule_id: "archives" }` and other rows omit the field

#### Scenario: Snapshots guard the additions
- **WHEN** the API snapshot suite runs
- **THEN** `FileColorSlot`, `Row.file_color` and `WindowResult.file_colors_recheck_at` appear in it

### Requirement: Colour rules are queried, previewed and replaced through typed contracts
The API SHALL expose `Query::FileColorRules`, which returns the ordered rules, the store revision, the load status (`missing`, `loaded`, or `load_failed` with path and message), and the limits. It SHALL expose `Query::FileColorPreview { rules, tab, offset, len }`, which evaluates a draft rule set against a tab's current window with `len` at most 200, without enumeration or I/O, and returns per-row slot and rule id plus validation issues. It SHALL expose `Command::SetFileColorRules { expected_revision, rules, dry_run, replace_unloadable }`, which validates with the loader's rules and replaces the ordered list atomically. Validation failures SHALL be typed and carry the rule index, id, field, message and fix. A stale revision SHALL produce a typed conflict. A successful non-dry-run write SHALL emit `Event::FileColorsChanged { revision }`, which is invalidation-only: consumers re-query their windows and the rules. All variants SHALL be transport-neutral and covered by the snapshot gate.

#### Scenario: Dry run validates without writing
- **WHEN** `SetFileColorRules` arrives with `dry_run = true` and a valid rule list
- **THEN** the result reports the would-be revision and the stored rules, the file and revision are unchanged, and no event is emitted

#### Scenario: Typed validation error
- **WHEN** `SetFileColorRules` carries a rule with `min_size = "2 GiB"` and `max_size = "1 GiB"`
- **THEN** the command fails with a typed error naming that rule's index and id, both fields, and a fix, and nothing is written

#### Scenario: Preview is bounded and side-effect free
- **WHEN** `FileColorPreview` is requested with `len = 500`
- **THEN** at most 200 rows are returned, no provider call is made, and stored rules are unchanged

#### Scenario: Change event invalidates windows
- **WHEN** rules are saved successfully
- **THEN** `FileColorsChanged` is emitted with the new revision and carries no rows or rules
