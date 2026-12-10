## ADDED Requirements

### Requirement: API exposes unpack and archive-test commands and bounded reports
`helm-api` SHALL expose `file.unpack` arguments (`dest`, `each_to_separate_subdir`, `preserve_paths`, `filter`, `conflict_policy`), `file.archive_test`, and a bounded verification result payload on completed `TestArchive` jobs, guarded by the API schema snapshot.

`Command::SubmitJob` SHALL accept `JobSubmission::Unpack` and `JobSubmission::TestArchive` with explicit source paths. Unpack submissions SHALL also carry the destination and extraction options, with `preserve_paths` defaulting to `true` when omitted. Both unpack entry points SHALL validate the full batch before queueing work.

#### Scenario: API snapshot includes unpack and archive-test contracts
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive unpack and archive-test shapes match the committed snapshot
