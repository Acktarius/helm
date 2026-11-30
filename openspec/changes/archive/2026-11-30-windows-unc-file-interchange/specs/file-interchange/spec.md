## ADDED Requirements

### Requirement: Windows network file imports

On Windows, clipboard paste and external file drop SHALL accept valid native UNC paths, including their extended-length form, as explicit sources. Helm SHALL access them through the OS filesystem using the supplied server and share. Path conversion SHALL perform no network I/O.

#### Scenario: Copy a file from a share without a drive letter

- **WHEN** an external clipboard or drop offers an OS-accessible file at a UNC path
- **THEN** the queued copy reads the exact source, writes matching content into the captured destination and preserves the source

#### Scenario: Refuse malformed Windows network paths

- **WHEN** a source is a device path, a URL or contains a dot segment
- **THEN** Helm refuses the import before submitting a mutation job
