## ADDED Requirements

### Requirement: Themed icons resolve from a name-derived type, never from the file
Helm SHALL resolve a file's icon from a content type derived from its **filename
alone**, behind an injectable platform service. Resolution MUST NOT open, read,
stat or otherwise access the file it depicts, and MUST NOT consult per-file
associations, embedded resources, or file contents. The service SHALL be keyed by
content type, so files sharing a type share one resolution and one cache entry.

#### Scenario: A large directory of one type costs one lookup
- **WHEN** icons are resolved for a visible window containing many files of the
  same type
- **THEN** the service is asked once for that type, and the number of
  resolutions is bounded by the window's distinct types rather than its file
  count

#### Scenario: Resolution touches no file
- **WHEN** an icon is resolved for a name whose file does not exist, is
  unreadable, or would block on access
- **THEN** resolution still answers from the name, performing no filesystem
  access to that path

#### Scenario: Directories and extensionless names still answer
- **WHEN** a directory, a dotfile with no further dot, or a name with no
  extension is resolved
- **THEN** the service returns the platform's type-appropriate icon or an
  explicit no-icon answer, never an error that would leave a row without any
  icon

### Requirement: Availability and absence are explicit
The service SHALL report whether themed icon resolution is available on the
running system, based on a real check rather than a compile-time assumption, and
SHALL return an explicit "no themed icon for this type" answer distinct from a
failure. Absence of a themed icon SHALL be ordinary operation and MUST NOT be
surfaced to the user as an error.

#### Scenario: No usable icon theme
- **WHEN** the environment provides no usable icon theme
- **THEN** the service reports itself unavailable, rows keep their bundled
  artwork, and no error is presented to the user

#### Scenario: A type the theme cannot answer
- **WHEN** a type resolves to no themed icon
- **THEN** the service reports that absence distinctly from a failure, and the
  caller falls back to bundled artwork silently

### Requirement: Delivered icon data is bounded and cached per type
Resolved icon data SHALL be bounded in retained bytes, not merely in entry count,
and SHALL be cached and delivered per content type so that each distinct type
crosses into the presentation layer at most once per session. Where the platform
offers a scalable form, it SHALL be preferred so that a larger configured icon
size does not degrade into an upscaled bitmap.

#### Scenario: Unusual variety cannot grow memory without limit
- **WHEN** windows are viewed containing many distinct file types in succession
- **THEN** retained icon data stays within its byte bound, with older entries
  evicted, and resolution continues to work afterwards

#### Scenario: One delivery per type
- **WHEN** several visible windows contain files of the same already-resolved
  type
- **THEN** the icon data for that type is delivered once and reused, not
  re-delivered per window or per row
