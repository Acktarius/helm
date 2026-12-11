## MODIFIED Requirements

### Requirement: Pack job creates an archive from sources
The operation engine SHALL accept a pack job that takes one or more source paths and a single destination archive path. The destination filename’s extension SHALL select the archive format among `.zip`, `.tar`, `.tar.gz`, `.tgz`, `.tar.xz`, `.txz`, `.tar.zst`, `.tzst`, `.tar.bz2`, `.tbz2`, and `.7z`. An unsupported destination extension (including `.iso` and `.rar`) MUST fail the job before mutating the destination. Directory sources SHALL be included recursively as archive members. Tar-family destinations SHALL be encoded as a stream from the tar builder through the compressor into the staged destination, without holding the whole archive in memory. Progress SHALL be reportable in member bytes; cancellation or failure before publish MUST leave no half-written archive observable at the destination path.

#### Scenario: Pack zip from two files
- **WHEN** a pack job runs with sources `a.txt` and `b.txt` and destination `out/backup.zip`
- **THEN** after completion `backup.zip` exists and listing/reading it yields members for `a.txt` and `b.txt` with matching bytes

#### Scenario: Pack 7z from files and directories
- **WHEN** a pack job runs with sources `a.txt` and `docs/` and destination `out/backup.7z`
- **THEN** after completion `backup.7z` exists and listing/reading it through the 7z provider yields `a.txt` and `docs/` members with matching bytes

#### Scenario: Pack compressed tar variants round-trip
- **WHEN** pack jobs run with sources `a.txt` and `docs/` and destinations `out/b.tar.xz`, `out/b.tar.zst`, and `out/b.tar.bz2`
- **THEN** each archive sniffs as its own kind and listing/reading it yields `a.txt` and `docs/` members with matching bytes

#### Scenario: Unknown extension refuses before write
- **WHEN** a pack job is submitted with destination `out/backup.rar` or `out/image.iso`
- **THEN** the job fails without creating or replacing the destination

#### Scenario: Cancel before publish leaves dest untouched
- **WHEN** a pack job is cancelled after scan but before the destination is published
- **THEN** the destination path either does not exist or still has its pre-job bytes

## ADDED Requirements

### Requirement: Pack can encrypt zip and 7z archives with a password
A pack job SHALL accept an optional encryption request `{ method: aes256, encrypt_names: bool }` with a password supplied through a write-only field. For `.zip` destinations every file member SHALL be encrypted with WinZip AES-256; ZipCrypto MUST NOT be offered for creation. For `.7z` destinations members SHALL be encrypted with AES-256, and `encrypt_names = true` SHALL also encrypt the archive headers, provided the 7z implementation passes a round-trip test against a 7-Zip-created reference fixture; otherwise encrypted `.7z` pack SHALL be refused with a typed `ArchiveEncryptionUnsupported` before any write. Encryption with a tar-family destination, `encrypt_names = true` with `.zip`, or an empty password SHALL be refused before any write. The password MUST NOT be stored in the job journal, job events, history, or API snapshots.

#### Scenario: AES zip round-trips with the password
- **WHEN** a pack job creates `out/secret.zip` from `a.txt` with method `aes256` and password `fixture-pw`
- **THEN** reading `a.txt` from the archive with an empty password source returns `ArchivePasswordRequired`, and with `fixture-pw` returns the original bytes

#### Scenario: Encrypted names are refused for zip
- **WHEN** a pack job targets `out/secret.zip` with `encrypt_names = true`
- **THEN** the job is refused with a typed error and no destination file is created

#### Scenario: Encryption with tar is refused
- **WHEN** a pack job targets `out/b.tar.xz` with an encryption request
- **THEN** the job is refused with a typed error before any write

#### Scenario: Pack password never reaches the journal
- **WHEN** an encrypted pack job with password `fixture-pw` completes
- **THEN** the queue journal, emitted job events, and job history contain no occurrence of `fixture-pw`
