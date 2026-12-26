## ADDED Requirements

### Requirement: Native icons match the displayed size
On Windows, per-type and shortcut lookups SHALL use the shell's small icon whenever it is at least as large as the requested size, and the large icon otherwise. Icons read from a program or icon file SHALL be requested at the exact size.

#### Scenario: A medium row at the system scale
- **WHEN** a type icon is requested at the size of the shell's small icon
- **THEN** the returned image has exactly that size rather than being a larger icon to shrink

## MODIFIED Requirements

### Requirement: Availability and absence are explicit
The service SHALL report whether themed icon resolution is available on the
running system, based on a real check rather than a compile-time assumption, and
SHALL return an explicit "no themed icon for this type" answer distinct from a
failure. When the Windows shell returns only its generic unassociated-file
placeholder, the service SHALL first look for an icon that an installed program
registers for the extension: the extension's own class, then the programs in its
"open with" list. That lookup SHALL use the extension alone and read icon
resources from local drives only. Absence of a themed icon SHALL be ordinary operation and MUST NOT be
surfaced to the user as an error. When the platform's shell returns only its
generic unassociated-file placeholder icon and no program registers one, the
service SHALL report explicit absence so callers fall back to Helm's bundled
category artwork instead of showing a blank generic sheet.

#### Scenario: No usable icon theme
- **WHEN** the environment provides no usable icon theme
- **THEN** the service reports itself unavailable, rows keep their bundled
  artwork, and no error is presented to the user

#### Scenario: A type the theme cannot answer
- **WHEN** a type resolves to no themed icon
- **THEN** the service reports that absence distinctly from a failure, and the
  caller falls back to bundled artwork silently

#### Scenario: Unregistered extension on Windows falls back to bundled artwork
- **WHEN** a per-type icon is requested on Windows for an unregistered
  extension whose shell lookup produces only the system's generic
  unassociated-document icon
- **THEN** the service reports explicit absence rather than returning the blank
  generic sheet, and the caller falls back to Helm's bundled artwork silently

#### Scenario: The default app is gone but another program registers an icon
- **WHEN** the shell answers `.epub` with the blank page because the chosen default app is no longer installed, and Calibre is in the extension's "open with" list with an icon
- **THEN** the service returns Calibre's icon

### Requirement: Bounded local-only per-file embedded icon resolution for self-iconized entries
Helm SHALL provide an injectable per-file embedded icon service exclusively for
an explicit allowlist of self-iconized entry types whose artwork is carried by
the entry itself: `.exe`, `.lnk`, `.ico`, `.cur`, `.ani`, and `.scr` files on
Windows; `.app` bundles and `.icns` files on macOS; and `.desktop` files on
Linux. Entries outside this allowlist MUST NOT trigger per-file icon extraction
and SHALL remain on per-type resolution.

Per-file extraction SHALL operate only on verified local filesystem paths. It
MUST skip remote providers, archive virtual entries, network shares and remote
drives, and cloud-only offline placeholder files so browsing never stalls on
network storage or triggers on-demand cloud downloads.

#### Scenario: Windows executable shows its own embedded icon
- **WHEN** a local `.exe` file carrying an embedded icon resource is resolved
  through the per-file embedded icon service
- **THEN** the service returns that executable's own icon rather than the
  generic `.exe` type icon

#### Scenario: Non-allowlisted file type never triggers per-file extraction
- **WHEN** a local `.dll`, `.txt`, `.json`, or ordinary directory is presented
- **THEN** per-file embedded icon extraction is refused or skipped, and the
  entry uses only name-derived per-type or bundled artwork

#### Scenario: Remote, network, archive, and cloud-placeholder entries are skipped
- **WHEN** an allowlisted entry lives on a remote provider, inside an archive,
  on a network share or remote drive, or is marked as an offline/cloud-only
  placeholder
- **THEN** per-file extraction performs no file content read, reports explicit
  absence, and leaves the entry on its per-type or bundled icon

#### Scenario: Missing, corrupt, or iconless executable falls back cleanly
- **WHEN** an allowlisted local file cannot be read, is corrupt, or contains no
  embedded icon
- **THEN** the service reports explicit absence without surfacing an error, and
  the caller keeps the per-type or bundled icon

#### Scenario: A stuck shortcut does not hold back other icons
- **WHEN** resolving a shortcut's icon waits on a target that does not answer
- **THEN** per-type icons continue to resolve without waiting for it
