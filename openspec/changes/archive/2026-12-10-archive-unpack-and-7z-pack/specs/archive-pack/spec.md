## MODIFIED Requirements

### Requirement: Pack job creates an archive from sources
The operation engine SHALL accept a pack job that takes one or more source paths and a single destination archive path. The destination filename’s extension SHALL select the archive format among `.zip`, `.tar`, `.tar.gz`, `.tgz`, and `.7z`. An unsupported destination extension MUST fail the job before mutating the destination. Directory sources SHALL be included recursively as archive members. Progress SHALL be reportable in member bytes; cancellation or failure before publish MUST leave no half-written archive observable at the destination path.

#### Scenario: Pack zip from two files
- **WHEN** a pack job runs with sources `a.txt` and `b.txt` and destination `out/backup.zip`
- **THEN** after completion `backup.zip` exists and listing/reading it yields members for `a.txt` and `b.txt` with matching bytes

#### Scenario: Pack 7z from files and directories
- **WHEN** a pack job runs with sources `a.txt` and `docs/` and destination `out/backup.7z`
- **THEN** after completion `backup.7z` exists and listing/reading it through the 7z provider yields `a.txt` and `docs/` members with matching bytes

#### Scenario: Unknown extension refuses before write
- **WHEN** a pack job is submitted with destination `out/backup.rar`
- **THEN** the job fails without creating or replacing `backup.rar`

#### Scenario: Cancel before publish leaves dest untouched
- **WHEN** a pack job is cancelled after scan but before the destination is published
- **THEN** the destination path either does not exist or still has its pre-job bytes
