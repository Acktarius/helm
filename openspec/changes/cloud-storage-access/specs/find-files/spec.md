## MODIFIED Requirements

### Requirement: Content coverage is truthful
Content criteria SHALL support contains, does-not-contain and regex with independent case and whole-word matching over bounded UTF-8 reads. A negative hit SHALL require a successful full read without a match. Read/decoding errors, unsupported content, online-only files and configured scan limits SHALL be skipped/unknown, never negative hits. Content search SHALL consult the shared content-access policy and MUST NOT open or read an online-only file; such a file SHALL be skipped with reason `online_only`. Counts and paged reasons SHALL distinguish intentional exclusions from incomplete coverage and root failure, and online-only skips SHALL count as incomplete coverage. Cancellation SHALL remain responsive during reads.

#### Scenario: Unreadable text is not a negative match
- **WHEN** a does-not-contain query encounters an unreadable or invalid UTF-8 file
- **THEN** it reports a skipped reason and never includes that file as a negative match, including through the CLI entry point

#### Scenario: Name-only search does not inspect content
- **WHEN** only name and metadata criteria are submitted
- **THEN** binary content does not cause a skip and no content reads are performed

#### Scenario: Online-only file is skipped, not downloaded
- **WHEN** a contains or does-not-contain query reaches a file whose availability is online-only
- **THEN** the file is reported skipped with reason `online_only`, counted as incomplete coverage, and no read is made for it

#### Scenario: Name search still finds online-only files
- **WHEN** only name criteria are submitted and a matching file is online-only
- **THEN** the file is a normal result and no content read is made
