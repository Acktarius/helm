# user-docs Specification

## Purpose
TBD - created by archiving change phase-7-docs. Update Purpose after archive.
## Requirements
### Requirement: User guide covers the daily-driver loop
The repository SHALL provide `docs/user-guide.md` written for end users (not
agents). It SHALL include sections that cover: opening the desktop app,
dual-pane and tab navigation, selection and copy/move/mkdir/delete (including
trash vs permanent delete), archives as directories, find/view/quick-view/
multi-rename, remote connections or OS-mounted network locations, and how to
reach settings / the live keymap reference (`helm-cli keymap list`). It SHALL
note major MVP limitations honestly where they affect daily use (e.g. unsigned
installers, NAS via OS mount).

#### Scenario: Required sections are present
- **WHEN** a reader opens `docs/user-guide.md`
- **THEN** the document contains identifiable sections for install/open,
  navigation, file operations, archives, find/view, connections, and settings
  or keymap

### Requirement: TC migration one-pager is a chord cheat sheet
The repository SHALL provide `docs/tc-migration.md` titled or subtitled so a
Total Commander user recognizes the “hands already know Helm” intent. It SHALL
present a chord comparison table for the core TC daily set and SHALL call out
documented deviations from ARCHITECTURE §7.2 (at least Ctrl+F and Ctrl+P).

#### Scenario: Core F-keys appear in the table
- **WHEN** a TC user opens `docs/tc-migration.md`
- **THEN** the cheat sheet includes F3–F8 (or equivalent view/edit/copy/move/
  mkdir/delete) mapped to Helm behavior

### Requirement: User docs are discoverable from the docs map
`docs/AGENT-INDEX.md` SHALL list the user guide and TC-migration docs. 
`docs/running-helm.md` SHALL point readers seeking end-user documentation to
those files (without rewriting running-helm into a user manual).

#### Scenario: Index links resolve
- **WHEN** a reader consults AGENT-INDEX for user documentation
- **THEN** rows exist linking to `user-guide.md` and `tc-migration.md`

