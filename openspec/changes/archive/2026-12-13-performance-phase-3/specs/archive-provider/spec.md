# Archive Provider — Performance Phase 3 Delta

## ADDED Requirements

### Requirement: Generation-keyed ZIP central-directory index and streaming local reads
`ZipArchiveProvider` MUST cache its parsed central-directory listing and member index keyed by the parent archive file's `(size, mtime)` stamp (invalidated on any archive mutation or parent file change) so repeated `list()` and `metadata()` calls do not re-read or re-parse the archive. For unencrypted members in local parent archives, `read()` MUST stream directly from a seekable file handle rather than loading the entire archive into memory.

#### Scenario: Repeated ZIP list and metadata calls reuse cached index and invalidate on change
- **WHEN** a caller invokes `list()` and `metadata()` multiple times against an unchanged ZIP archive
- **THEN** the central directory is parsed once and reused across calls
- **AND** modifying or replacing the archive file invalidates the cached index on the next access
