## MODIFIED Requirements

### Requirement: Automatic options explain their consequences

Explicit legacy daily scheduling and automatic set-aside and delete options SHALL remain available through the managed CLI with explanations and reviewed confirmation. Legacy review in Settings SHALL identify active schedules and their consequences and offer targeted retirement. New Developer Storage setup SHALL NOT expose daily policy editors. Enabling a legacy automatic option SHALL require an installed daily check and confirmation.

#### Scenario: Enable automatic set-aside
- **WHEN** a user enables automatic set-aside for a legacy location through the CLI
- **THEN** Helm states which folders it will move and when, and saves only after confirmation with an installed daily check

#### Scenario: Existing daily check
- **WHEN** protection is enabled alongside a daily task
- **THEN** Helm discloses the existing effects separately and leaves the task unchanged

## ADDED Requirements

### Requirement: Space checks have independent health

Helm SHALL measure space and outstanding commitments by physical volume before any inventory walk and publish the result independently of inventory completion. It SHALL keep measurement time, last complete inventory, pending coverage, actual failures and cleanup outcomes distinct. It SHALL keep normal inventory slices shorter than the five-minute cadence and coordinate simultaneous startup, scheduled, manual and job requests without overlapping destructive work. Contention SHALL return current activity without logging a false background failure or clearing a genuine failure. Failed measurements SHALL identify the affected volume and retain the age of the last valid reading.

#### Scenario: Seven-minute inventory
- **WHEN** a full inventory would take seven minutes and a second five-minute check falls due before it is complete
- **THEN** both checks publish fresh measurements for available volumes independently of the unfinished inventory
- **AND** the UI reports progress without claiming full coverage or waiting for the first successful space check

#### Scenario: Desktop opens during a scheduled check
- **WHEN** startup or another client encounters work already running
- **THEN** it reports the active work without starting a competing walk or publishing a background error
- **AND** participating jobs can still request admission against fresh free space

#### Scenario: Shortfall during partial inventory
- **WHEN** one drive falls below its goal during an incomplete scan and another drive is healthy
- **THEN** Helm prioritizes the affected drive, revalidates known candidates with current permissions and reports the remaining deficit and gaps
- **AND** the other drive retains an independent reading and is not cleaned for that shortfall

#### Scenario: One drive is offline
- **WHEN** one configured volume cannot be measured
- **THEN** its reading is labelled unavailable or stale and its cleanup is suspended while other volumes continue
