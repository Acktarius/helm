## ADDED Requirements

### Requirement: Bounded no-follow read of a small regular file
The local provider SHALL offer a bounded read of a small configuration file that opens the final path component without following a symbolic link or junction, confirms on the opened handle that the object is a regular file, never blocks on a FIFO, device or socket, and returns at most the requested limit plus one byte. A link, directory or special file SHALL return a typed refusal naming the path. Providers that do not implement this read SHALL report it unsupported through their capabilities rather than falling back to a following read, and the fake provider used by tests SHALL implement it with call counting.

#### Scenario: Final symlink is not followed
- **WHEN** the bounded read targets a path whose final component is a symbolic link to a regular file
- **THEN** it returns the typed link refusal and reads no bytes from the link target

#### Scenario: FIFO does not block
- **WHEN** the bounded read targets a named pipe on Unix
- **THEN** it returns the typed special-file refusal promptly without waiting for a writer

#### Scenario: Oversized file is cut at the limit
- **WHEN** a 1 MiB regular file is read with a 64 KiB limit
- **THEN** at most 64 KiB plus one byte is returned so the caller can report the size limit
