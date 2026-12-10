# archive-pack Specification

## Purpose
TBD - created by archiving change phase-4-archives-pack-7z-rar. Update Purpose after archive.

## Requirements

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

### Requirement: Pack conflicts use ConflictPolicy
When the destination archive path already exists, the pack job SHALL honour the job’s `ConflictPolicy` the same way copy does for an existing dest file (ask / overwrite / skip / fail as configured). Overwrite MUST replace the entire archive atomically only after a successful pack of the new content.

#### Scenario: Overwrite replaces whole archive
- **WHEN** destination `backup.zip` already exists and pack runs with overwrite
- **THEN** after completion the archive contains the new sources’ members, not a mix of old and new members from a torn write

#### Scenario: Fail policy leaves existing archive
- **WHEN** destination exists and conflict policy is fail
- **THEN** the job fails and the existing archive bytes are unchanged

### Requirement: file.pack submits pack with NameArgs
The command registry and workspace SHALL expose `file.pack` taking a non-empty name. Sources SHALL be the current selection, or the cursor entry when the selection is empty (same rule as `file.copy`). The destination SHALL be the other pane’s current directory joined with the supplied name. Keystroke submission SHALL use `ConflictPolicy::Ask` unless a later explicit policy override exists.

#### Scenario: Pack with selection and name
- **WHEN** two files are selected, the other pane is `/out`, and `file.pack` runs with name `bundle.zip`
- **THEN** a pack job is submitted with those sources and destination `/out/bundle.zip`

#### Scenario: Missing name is rejected
- **WHEN** `file.pack` is dispatched without a name
- **THEN** argument validation returns a typed error and no job is submitted
