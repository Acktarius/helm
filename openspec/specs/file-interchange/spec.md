# file-interchange Specification

## Purpose
TBD - created by archiving change desktop-file-tools. Update Purpose after archive.
## Requirements
### Requirement: Native file clipboard interoperability
The desktop SHALL offer Copy, Cut and Paste for files using native file-list clipboard formats on supported desktop platforms. Selection SHALL take precedence over cursor, empty or stale sources SHALL be refused, and OS handoffs SHALL require real OS-accessible paths. Requests SHALL be bounded by count and bytes and preserve exact paths. Ctrl+C/X/V SHALL apply to files only when a text-editing control does not own the input.

#### Scenario: Copy between Helm and the system file manager
- **WHEN** files are copied in either application and pasted into the other
- **THEN** the receiving application obtains the exact file paths and copies the files without deleting the sources

#### Scenario: Cut is a deferred move
- **WHEN** Cut is invoked and paste is cancelled, refused, or fails
- **THEN** Cut itself has removed no source, successful moves are accounted for, and clipboard handling does not repeat a destructive move or overwrite a newer clipboard owner

#### Scenario: Accepted Cut cannot submit a second move
- **WHEN** a pasted Cut has returned an accepted queue job and the same offer is pasted again
- **THEN** Helm refers to that job without resubmitting or automatically resuming it, including after failure, cancellation or a partial result

#### Scenario: Clipboard replacement survives completion
- **WHEN** a move completes after another application or user action has replaced the clipboard
- **THEN** reconciliation preserves that replacement; automatic clearing is allowed only where the platform can preserve ownership atomically, after completion without skipped or failed items

### Requirement: Imports use queued operations
Clipboard pastes and external file drops SHALL submit explicit sources and a captured destination through Helm's existing operation engine. Conflict decisions, errors, progress and supported undo SHALL retain existing semantics. A stale destination SHALL be refused rather than silently redirected. Clipboard URLs or arbitrary text MUST NOT become shell instructions or implicit remote downloads.

#### Scenario: Paste creates a real queued copy
- **WHEN** an external file list is pasted into the active pane
- **THEN** a queued copy produces matching destination content and the normal conflict policy applies

#### Scenario: Slow source preparation does not block navigation
- **WHEN** an imported source's metadata or recursive operation scan is held pending
- **THEN** import has returned a queued job and listing queries and navigation remain available

#### Scenario: Unsupported data does no work
- **WHEN** malformed file lists, unsupported URI schemes, or invalid destinations are submitted
- **THEN** Helm reports an actionable refusal and creates no mutation job

### Requirement: OS drag handoffs
Helm SHALL export OS-accessible files through native file drag data and accept external OS file drops at a pane's current directory. External imports SHALL default to copy when the platform does not reliably expose move intent. Export cancellation SHALL not delete sources. Existing internal copy and Shift-move behavior SHALL remain available, with temporary destination feedback and no recursive hovered-directory targeting.

#### Scenario: Drag to another application
- **WHEN** a local file is dragged from Helm into an editor or upload target
- **THEN** the target receives a native file reference, and cancellation leaves the source untouched

#### Scenario: External drop into a pane
- **WHEN** OS file paths are dropped over a pane
- **THEN** Helm queues a copy to that pane's captured current directory and clears drop feedback on every terminal path
