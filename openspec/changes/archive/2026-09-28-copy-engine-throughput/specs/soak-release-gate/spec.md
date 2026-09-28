## MODIFIED Requirements

### Requirement: Nightly soak workflow is committed and dispatchable
The repository SHALL carry a soak workflow with both a nightly cron schedule and a
manual dispatch trigger, running `soak all --profile smoke --check` on both a Linux and a Windows runner
and uploading each run's JSONL report as a build artifact. While repository CI remains disabled, the
workflow SHALL remain dispatchable and carry the same explicit re-enable convention
the main CI workflow uses, so promotion to a scheduled gate is a trigger change, not
new work.

#### Scenario: Dispatch runs the smoke suite
- **WHEN** the soak workflow is manually dispatched
- **THEN** it runs `soak all --profile smoke --check` and uploads the run's JSONL report artifact

#### Scenario: Both platforms are gated
- **WHEN** the nightly soak workflow runs
- **THEN** the smoke suite runs on a Linux runner and on a Windows runner, each uploads its own JSONL report, and a failing gate on either platform fails the workflow
