## ADDED Requirements

### Requirement: The TUI search workspace exposes the search method and index source
The TUI search workspace SHALL offer a Search method field cycling Folders, Index when possible and Index only (`index` `off`, `auto`, `require`). The field SHALL be prefilled from `find.use_system_index` and SHALL show the backend availability from `Query::FindIndexStatus`. The status line SHALL name, from shared status only, whether results came from the index (backend and freshness), any fallback reason, the stale-entry count and partial coverage. A key action SHALL re-run the submitted criteria with `index: off`. An `IndexUnavailable` start rejection SHALL leave the form, prior results and pane state intact, with the typed reason shown.

#### Scenario: Index source in the status line
- **WHEN** a TUI search is answered from a fake index with `AsOf` freshness
- **THEN** the status line names the backend and the index age, and does not show the complete-folder-search label

#### Scenario: Require rejection keeps the workspace
- **WHEN** the user submits with Index only and core returns `IndexUnavailable`
- **THEN** the TUI shows the reason, and the form and last results stay unchanged
