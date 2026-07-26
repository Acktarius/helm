# local-provider Specification

## Purpose
TBD - created by archiving change phase-1-vfs-listing. Update Purpose after archive.
## Requirements
### Requirement: Local provider lists real directories
`helm_vfs::local::LocalProvider` SHALL implement `VfsProvider` over a root `PathBuf`, streaming directory entries via `read_dir` with metadata taken from the directory entry (`DirEntry::metadata` — an `lstat` per entry on Linux, fanned out across a bounded worker pool because it dominates the cost of a large listing; no *second* stat beyond symlink-target resolution), declaring `list`, `metadata`, and `watch` in its capabilities.

#### Scenario: Temp dir listed through the trait
- **WHEN** a test creates files and subdirectories in a temp dir and calls `list` through the `VfsProvider` trait
- **THEN** every created entry is yielded with correct name, file type, and size

#### Scenario: Enumeration streams
- **WHEN** `list` is called on a large directory
- **THEN** entries are yielded incrementally from the `ListingStream` without materializing the full directory first

### Requirement: Symlink-aware metadata
The local provider MUST report symlinks as symlinks (`symlink_metadata` semantics), including broken links, with the target kind resolved when the target exists.

#### Scenario: Broken symlink listed
- **WHEN** a directory contains a symlink whose target does not exist
- **THEN** `list` yields the entry as a symlink with no target kind, and MUST NOT fail the enumeration

#### Scenario: Symlink to directory
- **WHEN** a directory contains a symlink pointing at a directory
- **THEN** the entry's file type is symlink with directory target kind

### Requirement: Hidden flag mapping
The local provider SHALL set `is_hidden` for dotfiles on Unix and for entries carrying `FILE_ATTRIBUTE_HIDDEN` on Windows.

#### Scenario: Dotfile hidden on Unix
- **WHEN** a Unix directory contains `.config`
- **THEN** its metadata has `is_hidden = true`

### Requirement: Hostile filenames round-trip
The local provider MUST list and stat entries with hostile names — unicode normalization pairs, emoji, newlines, trailing dots/spaces (where the OS permits), and non-UTF-8 bytes on filesystems that allow them — returning names that round-trip exactly for use in subsequent operations. Fixtures carry per-OS applicability flags.

#### Scenario: Non-UTF-8 name on Linux
- **WHEN** a Linux test creates a file whose name is invalid UTF-8 bytes
- **THEN** `list` yields it with an exact-round-trip `VfsName` and `metadata` on that name succeeds

#### Scenario: Hostile fixture matrix green
- **WHEN** the hostile-filename fixture suite runs in CI on Linux, Windows, and macOS
- **THEN** every fixture applicable to that OS passes

### Requirement: Windows long paths
On Windows the local provider SHALL handle paths exceeding 260 characters (extended-length `\\?\` semantics) for `list` and `metadata`.

#### Scenario: Deep tree listed on Windows
- **WHEN** a Windows test builds a directory tree whose absolute paths exceed 260 characters
- **THEN** `list` and `metadata` succeed on the deep entries

### Requirement: Directory watch via notify
`LocalProvider::watch` SHALL return a channel-backed `WatchStream` of per-directory (non-recursive) events mapped to `Created`/`Modified`/`Deleted`, mapping ambiguous, coalesced, or overflowed backend events to `Rescan`, and dropping the underlying watcher when the stream's cancellation guard is dropped.

#### Scenario: Create event observed
- **WHEN** a watch is active on a temp dir and a file is created in it
- **THEN** the stream yields a `Created` (or `Rescan`) event for that directory within the test timeout

#### Scenario: Watch cancellation releases resources
- **WHEN** the `WatchStream`'s guard is dropped
- **THEN** the underlying `notify` watcher is dropped and the stream terminates

