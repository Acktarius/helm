## ADDED Requirements

### Requirement: API exposes unpack and archive-test commands and bounded reports
`helm-api` SHALL expose `file.unpack` arguments (`dest`, `each_to_separate_subdir`, `preserve_paths`, `filter`, `conflict_policy`), `file.archive_test`, and a bounded verification result payload on completed `TestArchive` jobs, guarded by the API schema snapshot.

#### Scenario: API snapshot includes unpack and archive-test contracts
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive unpack and archive-test shapes match the committed snapshot
