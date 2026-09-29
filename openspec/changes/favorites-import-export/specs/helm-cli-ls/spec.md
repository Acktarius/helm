## ADDED Requirements

### Requirement: helm-cli imports and exports favorites headlessly
`helm-cli hotlist import --from <total-commander|tc|double-commander|dc|explorer|gtk|helm> [FILE]` SHALL compute a preview through the shared import commands against `--store PATH` (default `data_dir()/hotlist.toml`) and `--connections-store PATH`. It SHALL accept `--encoding`, repeated `--set-var NAME=VALUE`, `--select IDS` or `--select-all`, and `--exclude IDS`. It SHALL print one machine-readable summary record and one record per candidate. With `--dry-run` it SHALL write nothing and exit zero when the preview succeeds. Without `--dry-run` it SHALL apply in the same process. With `--expect-digest` and `--expect-revision` it SHALL refuse to apply when the source bytes or store revision differ from a previous dry run. After apply it SHALL print the created IDs and new revision. `helm-cli hotlist export --format <helm|gtk> FILE [--overwrite]` SHALL write through the shared export command and print counts written and dropped. Typed failures SHALL exit non-zero, say what failed and why, and never print credentials. `helm-cli workspace` directives SHALL drive preview, paged preview queries, apply, cancel, export and the favorites Undo command in one session.

#### Scenario: Dry run changes nothing
- **WHEN** `helm-cli hotlist import --from tc wincmd.ini --dry-run` runs against an existing store
- **THEN** it prints the summary and candidate records, exits zero, and the store file bytes are identical afterwards

#### Scenario: Apply is bound to the dry run
- **WHEN** a dry run reports a digest and revision and the store changes before `--expect-revision` is used to apply
- **THEN** the command exits non-zero with a revision conflict and writes no favorite

#### Scenario: Workspace session imports and undoes
- **WHEN** a workspace script previews a fixture, applies it, queries favorites, runs the favorites Undo and queries again
- **THEN** the first query contains the imported records and the second equals the pre-import collection
