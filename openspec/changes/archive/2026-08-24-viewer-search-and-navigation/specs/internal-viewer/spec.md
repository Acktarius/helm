## ADDED Requirements

### Requirement: Text viewer search is bounded, cancellable, and session-owned

Each F3 and quick-view `ViewerSession` SHALL support a single-line, non-empty
literal text search with optional exact-case matching. Search MUST run outside
the serialized command path, MUST use bounded `ReadHandle::read` buffers, MUST
NOT retain every match or load the full file, and MUST expose searching,
found, not-found, and failed states with byte progress. Starting replacement
work, switching mode, closing the session, or retargeting quick view SHALL
cancel the superseded generation, whose result MUST NOT become current.

Case-insensitive matching SHALL fold ASCII letters and otherwise compare UTF-8
bytes exactly, consistent with find-content matching. Search in hex or image
mode and needles containing a line break SHALL fail with a typed reason without
discarding the last good viewer window.

#### Scenario: Match crosses a read boundary
- **WHEN** a text needle starts in one bounded read chunk and ends in the next
- **THEN** search finds its absolute byte range and line without any read buffer exceeding the configured chunk size

#### Scenario: Huge no-match scan stays responsive and bounded
- **WHEN** a search scans a huge declared text file that does not contain the needle
- **THEN** the command returns after starting cancellable work, progress advances through bounded reads, and the session settles as not found without storing the file

#### Scenario: Superseded quick-view search cannot land
- **WHEN** quick view starts searching file A and the pane cursor retargets quick view to file B before A settles
- **THEN** A's worker is cancelled and no result or highlight from A is reported by B's session

#### Scenario: Unsupported mode is typed
- **WHEN** search is requested while the targeted viewer session is in hex or image mode
- **THEN** the command returns a typed unsupported-viewer-search-mode error and the held window remains usable

### Requirement: Viewer match navigation retains one candidate and wraps honestly

The viewer SHALL navigate to the next or previous literal match relative to
the active match or supplied anchor line. Forward and backward navigation SHALL
wrap at most once across a file boundary, SHALL report whether the landed match
wrapped, and SHALL retain at most the current candidate rather than an
unbounded match list. Overlapping matches SHALL remain reachable by advancing
at least one byte from the active match start.

#### Scenario: Next match advances and wraps
- **WHEN** next is requested repeatedly for a file with distinct matches before and after the anchor
- **THEN** matches land in forward byte order and the first match is reached after one reported wrap from the last

#### Scenario: Previous match retains only the predecessor
- **WHEN** previous is requested from a later match
- **THEN** the worker may scan from the start but retains and lands only the last eligible preceding match

#### Scenario: No match is not a failure
- **WHEN** a complete bounded scan finds no occurrence
- **THEN** search settles as not found with no active match and no provider error

### Requirement: Viewer goto-line is one-based and target-aware

The system SHALL provide a registered goto-line behavior for either the F3 or
quick-view text session. Callers SHALL provide a one-based line number. Core
SHALL use the existing bounded sparse text index to prove and publish the
zero-based target line with a monotonic navigation revision. A line beyond EOF
MUST settle as a typed out-of-range result rather than silently clamping.

#### Scenario: Goto a valid deep line
- **WHEN** goto-line names a valid line beyond the currently indexed prefix
- **THEN** bounded indexing reaches that line and the target session reports a new navigation revision for exactly that line

#### Scenario: Goto beyond EOF is refused
- **WHEN** goto-line names a line after the file's final line
- **THEN** core reports a typed out-of-range error and does not publish the requested line as current

#### Scenario: Quick-view target does not move F3
- **WHEN** goto-line targets quick view while an independent F3 viewer is open
- **THEN** only quick view's navigation state changes

