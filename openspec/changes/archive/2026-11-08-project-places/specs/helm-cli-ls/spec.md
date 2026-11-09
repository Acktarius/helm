## ADDED Requirements

### Requirement: helm-cli lists and checks project places
`helm-cli project-places list <path>` SHALL run the same core discovery for a named local folder, bypassing the session cache and the disable setting, and print the project root, file, status, revision, entries (identity, label, group, relative target, absolute destination) and diagnostics, as text or with `--json` as one JSON record per line. It SHALL exit zero for none, active, invalid and not-applicable statuses and non-zero with a typed error when the path cannot be resolved or is not a folder. `helm-cli project-places check <file>` SHALL validate a named places file with the same schema and limits without discovery, print diagnostics and exit non-zero when invalid. Under `helm-cli workspace`, `query project-places <left|right>` SHALL print the pane's cached project observation, and the project commands SHALL be reachable through `exec`. Product loops SHALL assert domain state — pane listings, favorites store contents and provider call counts — not only printed text.

#### Scenario: List from a nested folder
- **WHEN** `helm-cli project-places list /work/helm/crates/core` runs against a fixture whose root holds a valid project file
- **THEN** it prints root `/work/helm`, status active and each place's relative target and absolute destination

#### Scenario: Check reports an escaping target
- **WHEN** `helm-cli project-places check` is given a file containing `target = "../x"`
- **THEN** it prints a diagnostic naming the entry and the `..` segment and exits non-zero

#### Scenario: Workspace script navigates a project place
- **WHEN** a workspace script queries the left pane's project places and activates one into the right pane
- **THEN** a following `query window right` shows the target folder's entries and the left pane's path and selection are unchanged
