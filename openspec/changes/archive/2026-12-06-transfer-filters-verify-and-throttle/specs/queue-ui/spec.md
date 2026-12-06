## ADDED Requirements

### Requirement: Transfer views show filter, verify and limit outcomes
Transfer Details and history SHALL show:
- a job's filter (its parsed lists) and its counts of excluded files, pruned folders and folders not created;
- its verified and verify-failed file counts;
- its effective speed limit, and whether it is currently waiting on that limit.

Filter counts SHALL NOT be presented as skipped conflict work or as errors. Verify failures SHALL appear in the Issues tab as ordinary item failures naming the file and the kind (`verify_mismatch` or `verify_unreadable`). The current-file track SHALL label read-back as verifying rather than copying. A job that verified every file SHALL say so in its terminal presentation. These views SHALL read the job's bounded observation fields and SHALL NOT compute counts themselves.

#### Scenario: Filtered job in history
- **WHEN** a copy that excluded 12 files and pruned 2 folders completes without failures
- **THEN** its history entry is neutral, not an error, and lists 12 files excluded and 2 folders pruned by the filter

#### Scenario: Verify failure is presented as an issue
- **WHEN** a verified job records one `verify_mismatch`
- **THEN** Details' Issues tab lists that file with a mismatch reason, and the overall counts show the other files as verified

#### Scenario: Read-back is labelled
- **WHEN** the current item is being read back for verification
- **THEN** the current-file track is labelled as verifying, and its bytes are the read-back progress

### Requirement: A job's speed limit is adjustable from its Details
Transfer Details SHALL offer a keyboard-operable speed-limit control for queued, running, paused and parked copy or move jobs. The control SHALL show the current per-job limit and the global limit, and SHALL dispatch the shared speed-limit command. The new value SHALL be shown only after the engine confirms it. A refusal SHALL keep the previous value and show the typed reason. The desktop and TUI SHALL both provide it.

#### Scenario: Lifting a limit from Details
- **WHEN** the user sets a running job's limit to off in Details
- **THEN** the shared command is dispatched, Details shows "No limit" after confirmation, and the measured rate rises as fresh samples arrive

#### Scenario: Refused change keeps the old value
- **WHEN** the user enters a limit below the minimum
- **THEN** Details shows the typed range error with a fix and the job keeps its previous limit
