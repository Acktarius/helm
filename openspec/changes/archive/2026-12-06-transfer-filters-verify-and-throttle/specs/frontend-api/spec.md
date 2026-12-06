## ADDED Requirements

### Requirement: Transfer options and speed-limit control cross the wire as bounded typed data
The frontend API SHALL add these items additively:
- `TransferOptions` (`filter` with `include` / `exclude_files` / `exclude_folders` / `match_case`, `verify`, `speed_limit`) on Copy, Move and their exact-target and captured-destination submissions;
- a `ParseTransferFilter` query that returns the typed filter or a typed error for the dialog's live interpretation;
- a `SetJobSpeedLimit { job, limit }` command with typed refusals (out of range, terminal job, not a transfer);
- job observation fields for filter counts, verified and verify-failed counts, effective per-job and global limits, and a waiting-on-limit flag;
- per-file `verifying` phase and `verified` / `verify_failed` outcomes;
- item failure kinds `verify_mismatch`, `verify_unreadable` and refusal `verify_unavailable`;
- `transfer.verify` and `transfer.speed_limit` as optional fields of the settings query and `UpdateSettings`.

Pattern lists SHALL stay within the filter caps. No field SHALL grow with job size. Omitted options SHALL mean today's behaviour. The schema snapshot SHALL be updated deliberately, with the API version narrative noting the additions. Desktop TypeScript types SHALL be regenerated from it.

#### Scenario: Omitted options keep old submissions valid
- **WHEN** a client sends a Copy submission without `TransferOptions`
- **THEN** it is accepted and runs unfiltered, unverified and unlimited

#### Scenario: Speed-limit command is typed end to end
- **WHEN** `SetJobSpeedLimit` names a completed job
- **THEN** the reply is a typed terminal-job refusal, not a string error

#### Scenario: Snapshot guard covers the additions
- **WHEN** the API snapshot tests run
- **THEN** the new types, fields, query, command and error kinds appear in the reviewed snapshot
