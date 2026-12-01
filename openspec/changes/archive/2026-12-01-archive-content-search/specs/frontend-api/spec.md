## ADDED Requirements

### Requirement: API carries archive-search criteria and archive coverage counters
`helm-api` SHALL expose additive `search_archives` and `max_archive_depth` fields on `FindCriteriaSnapshot` / `find.start` arguments, plus archive inspection and skipped-archive counters on `FindProgress` / `FindCoverage`, guarded by the API schema snapshot.

#### Scenario: API snapshot covers archive-search Find fields
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the updated Find criteria and coverage shapes match the committed snapshot
