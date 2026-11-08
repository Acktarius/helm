## ADDED Requirements

### Requirement: Strict node metadata does not resolve link targets
The provider seam SHALL offer optional `metadata_no_follow` with a separate capability flag and a default unsupported implementation. LocalProvider SHALL sample the final node without following a symbolic link, junction or other link-type reparse point and SHALL NOT perform a following lookup to enrich its target kind. It SHALL NOT call ordinary enriched metadata and discard the target hint afterwards. Ordinary metadata and listing SHALL retain their existing symlink target-kind contract. MountedProvider SHALL delegate the strict operation by path and conservatively combine its capability; unsupported providers SHALL NOT fall back to ordinary metadata. FakeVfs SHALL implement and count the strict operation separately. Project discovery and below-root activation checks SHALL use only this strict probe.

#### Scenario: A project link target is never probed
- **WHEN** discovery or activation samples a symbolic link through strict metadata
- **THEN** the link node is reported without a following target lookup, and no target path or network location is contacted by that probe

#### Scenario: Ordinary metadata still enriches links
- **WHEN** an ordinary listing or metadata caller samples an existing symlink
- **THEN** its target-kind hints remain available according to the existing local-provider contract

#### Scenario: A provider lacks strict metadata
- **WHEN** strict metadata is requested from a provider that does not advertise it
- **THEN** it returns typed unsupported without falling back to enriched metadata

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
