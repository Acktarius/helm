## ADDED Requirements

### Requirement: Item activation dispatches exactly one validated target

The shared `file.activate` command SHALL activate only the current item or an explicitly validated rendered target, independent of marked batch sources. It SHALL navigate directories, synthetic parents and supported archives through existing navigation semantics, launch a platform-runnable application/executable, or open an ordinary local file with its association. Existing Find-result activation SHALL retain reveal-parent-and-cursor behavior. OS handoffs SHALL preserve unrelated marks and Helm’s logical pane focus; navigation SHALL retain existing selection-reset rules. Explicit `nav.enter`, F3 View, F4 Edit and `file.open_system` SHALL retain their existing meanings.

#### Scenario: Marked peers are not opened
- **WHEN** alpha and charlie are marked while echo is activated
- **THEN** only echo is opened or launched and unrelated marks remain

#### Scenario: Directory archive and parent activation
- **WHEN** a directory, supported archive or flagged parent is activated
- **THEN** the corresponding enter, mount/browse or parent navigation runs once

#### Scenario: Stale click refuses
- **WHEN** a rendered activation source refers to a replaced listing/session or target generation
- **THEN** no replacement file is opened or executed and a typed refusal is returned

#### Scenario: Find result keeps its navigation contract
- **WHEN** a result row in an existing Find view is activated
- **THEN** Helm reveals the result in its parent with the appropriate cursor

### Requirement: Executable activation uses platform execution semantics

Runnable classification and execution SHALL happen on demand behind the core/platform boundary. POSIX regular executables SHALL respect execute permissions and supported interpreter/shebang rules; macOS application bundles and Windows runnable types SHALL use their native platform launch route. Exact paths SHALL be passed through structured arguments or native APIs without command-string interpolation. Unsupported executable/script forms and non-OS-mapped paths SHALL produce a typed refusal rather than guessed execution. Launch SHALL run off the workspace lock and remain detached from workspace lifetime. Reported success SHALL mean the OS accepted the handoff, not proof of a displayed application window; exposed association/spawn failures SHALL be surfaced to the user.

#### Scenario: Executable writes one marker
- **WHEN** a controlled runnable local fixture is activated
- **THEN** the exact target launches once with its containing directory as working directory where direct execution applies, and one expected marker is produced

#### Scenario: Metacharacters remain filename characters
- **WHEN** an executable path contains spaces and shell metacharacters
- **THEN** only that path is passed to the launcher and no interpolated command runs

#### Scenario: Unavailable target gives a reason
- **WHEN** the OS handler is missing, execution is unsupported or a target cannot map to an OS path
- **THEN** the command exposes a useful typed reason and does not silently do nothing

#### Scenario: Ordinary association opens
- **WHEN** a file with a controlled registered association is activated
- **THEN** the handler receives the intended path once
