## ADDED Requirements

### Requirement: Desktop Find offers the system index as a search method
The Search page SHALL include a **Search method** control with the choices "Search folders", "Use <backend> when possible" and "Only use <backend>". These map to `index` `off`, `auto` and `require`, and the control is prefilled from `find.use_system_index`. Beside the control, the page SHALL show the current availability from `Query::FindIndexStatus`: the backend name, whether it is available, its freshness, and for each drafted root whether it is covered. When the backend is unavailable, the page SHALL show the typed reason's fix sentence. When the platform has no backend, the method SHALL be disabled with a reason. Changing the method SHALL NOT start a search or count as an Advanced option. Opening the dialog SHALL NOT probe the index more than once per status cache period.

#### Scenario: Unavailable index explains itself
- **WHEN** the dialog opens on Windows and Everything is not running
- **THEN** the Search method area reads that Everything is not running, gives the fix sentence, and "Search folders" remains selectable

#### Scenario: Required method refusal keeps results
- **WHEN** the user chooses "Only use Everything" for a root Everything does not cover and submits
- **THEN** the dialog shows the `IndexUnavailable` reason inline and the previous results stay listed with their original label

### Requirement: Desktop results show the index source and a folder-search retry
When any root was index-answered, the results footer and the fed pane's search chrome SHALL name the source, for example "From the Everything index · live" or "From the locate index · updated 30 h ago". They SHALL also list the backend's omissions, the stale-entry count when non-zero, and partial coverage when the limit was reached. Roots that fell back SHALL show their reason ("Searched folders: Everything is not running"). A **Search folders instead** action SHALL submit the same criteria with `index: off`. An index-answered search SHALL NOT be presented with the complete-folder-search state.

#### Scenario: Index answer is labelled
- **WHEN** a search is answered from the index
- **THEN** the footer names the backend and freshness, and the completed state is distinct from a complete folder search

#### Scenario: Search folders instead re-runs as a walk
- **WHEN** the user activates Search folders instead on index-answered results
- **THEN** `find.start` is dispatched with the submitted criteria and `index: off`, and the new results are labelled as a folder search
