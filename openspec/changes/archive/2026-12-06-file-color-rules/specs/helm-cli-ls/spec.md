## ADDED Requirements

### Requirement: ls prints the bounded window as JSON with file colours
`helm-cli ls` SHALL accept `--json`, printing the requested window as a JSON object: `total`, `generation`, `complete`, optional `file_colors_recheck_at`, and `rows` with each row's wire fields including optional `file_color { slot, rule_id }`. As in text mode, the parent entry SHALL be excluded by its wire flag. `ls` SHALL load colour rules from the default store or from `--file-colors-store <path>`. A store that fails to load SHALL NOT fail the listing; the JSON SHALL carry a `file_colors_error` message instead. Text output SHALL remain unchanged.

#### Scenario: JSON rows carry colours
- **WHEN** `helm-cli ls <dir> --json --file-colors-store <rules>` lists a directory containing `a.zip` and `b.txt` with an archives rule
- **THEN** the JSON row for `a.zip` has `file_color.slot = "orange"` and `file_color.rule_id = "archives"`, `b.txt` has no `file_color`, and no row is the parent entry

#### Scenario: Broken rules do not break ls
- **WHEN** `--file-colors-store` points at a malformed file
- **THEN** `ls --json` still lists the directory, rows carry no colours, and `file_colors_error` names the file and problem

#### Scenario: Text output is unchanged
- **WHEN** `helm-cli ls <dir>` runs without `--json` and rules are stored
- **THEN** stdout is identical to the output with no rules stored
