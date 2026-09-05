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

### Requirement: User docs explain live Keyboard Help and V2-b input coverage
The user guide and desktop-running documentation SHALL explain that F1 opens a searchable reference generated from the active command registry and keymap, including alternate and unbound commands, and that bindings changed in Settings appear after reopening Help. The V2 plan SHALL mark Help and final pointer and keyboard acceptance complete only after the exact packaged-WebKit product loop passes.

#### Scenario: User finds current shortcuts without static drift
- **WHEN** a user reads the desktop help documentation
- **THEN** it directs them to F1 and states that Help reflects the active keymap rather than a compiled shortcut table

#### Scenario: V2-b status names executed evidence
- **WHEN** the final product loop is green
- **THEN** the V2 plan records the packaged pointer and keyboard workflow outcomes and marks V2-b complete

### Requirement: User docs explain global undo and its limits
The user guide, keybinding reference, TC migration table, and running guide SHALL
document `Ctrl+Z` / `file.undo` as one global undo step. They SHALL list
the supported operation classes, state that focus/pane does not select the
action, and explain busy, stale/collision, unsupported-provider, replaced,
and spent states in plain language.

#### Scenario: Permanent delete is not advertised as recoverable
- **WHEN** a user reads the file-operation and undo documentation
- **THEN** Shift+Delete remains described as permanent and excluded from global undo

#### Scenario: Icon placement is documented consistently
- **WHEN** a user reads the desktop controls section
- **THEN** it identifies the undo arrow beside global queue progress and gives the same `Ctrl+Z` shortcut shown by the live UI

### Requirement: Assisted SMB mount is documented as OS-owned
User and operator docs SHALL describe Linux desktop Connect and open as showing the OS
(GVfs/GTK) login dialog, not as success of a system file manager, and SHALL
NOT tell desktop users to run `gio mount` in a terminal to authenticate.
CLI `--open` MAY still be documented as a terminal prompt. Helm MUST NOT be
described as storing an SMB password.

#### Scenario: User guide names the OS login dialog
- **WHEN** a reader opens the network-locations section of the user guide
- **THEN** Connect and open on Linux desktop is described as the OS credential dialog
  (not a terminal `gio mount` step)

#### Scenario: Guide says an already-mounted share just opens
- **WHEN** a reader opens the NAS / SMB section of the user guide
- **THEN** it says Open goes to an already-mounted share and does not treat
  “already mounted” as an error

#### Scenario: Guide names the visible connection actions
- **WHEN** an operator reads the Connect to server section
- **THEN** it documents Connect and open as OS mount/auth, explicit saved SMB rows, share browsing/disconnect, and connect-at-startup without claiming Helm mounted the share itself

