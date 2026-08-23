# internal-viewer Specification

## Purpose
Streaming F3 internal viewer (text/hex/image-meta) over VFS ReadHandle.
## Requirements
### Requirement: Viewer opens any readable VFS path without full-file load
The system SHALL provide a ViewerSession that opens a caller-supplied file
`VPath` via `VfsProvider::metadata` and `VfsProvider::read`. All product-path
reads MUST use incremental `ReadHandle::read` with bounded buffers. The viewer
MUST NOT load an entire file into memory via `read_to_end` (or equivalent) on
the product path. Opening a directory or unreadable path MUST return a typed
error.

#### Scenario: Open small text file
- **WHEN** `view.open` targets a readable regular file with UTF-8 text
- **THEN** a viewer session is active and a window query returns text rows

#### Scenario: Large file uses bounded buffers
- **WHEN** the viewer opens a multi-gigabyte FakeVfs declared-size file
- **THEN** window queries succeed while only bounded chunk/window buffers are
  allocated (verified by unit test / code contract, not wall-clock)

#### Scenario: Directory open is refused
- **WHEN** `view.open` targets a directory
- **THEN** a typed error is returned and no session remains active

### Requirement: Text mode is windowed with encoding detection

Text mode SHALL expose a bounded window of lines addressed by offset/length.
Encoding detection MUST be at least: BOM-aware UTF-8 when valid, otherwise
lossy UTF-8, and the session MUST report which encoding was used. Jumping to a
previously indexed region MAY re-open the path and skip to a stored byte
offset; requesting past the indexed prefix MUST continue scanning forward.

A text window answer SHALL additionally report the byte position of the
window's first line within the file, so a consumer can present an honest
position (e.g. a percentage over the known file size), and SHALL report how
many lines the session has indexed so far together with whether indexing is
exhausted, so a consumer can size a scroll surface over the indexed prefix.

#### Scenario: UTF-8 text window
- **WHEN** a UTF-8 file is opened in text mode and a window is queried
- **THEN** the returned rows contain the expected line text and encoding is
  reported as UTF-8 (or equivalent)

#### Scenario: Invalid UTF-8 uses lossy fallback
- **WHEN** a file contains non-UTF-8 bytes and is opened in text mode
- **THEN** the session reports lossy UTF-8 (or equivalent) and still returns a
  window without panicking

#### Scenario: Window pages lines
- **WHEN** more lines exist than the requested window length
- **THEN** `query_window(0, n)` returns at most `n` lines

#### Scenario: Window reports its byte position
- **WHEN** a text window is queried at a non-zero line offset
- **THEN** the answer reports the byte position of the window's first line,
  consistent with the bytes preceding it in the file

#### Scenario: Indexed-prefix extent is reported
- **WHEN** a text window is queried before the file is fully indexed
- **THEN** the answer reports the indexed line count so far and that
  indexing is not exhausted; after the last line is reached, a subsequent
  answer reports exhausted

### Requirement: Hex mode exposes byte windows

Hex mode SHALL present a bounded window of hex dump rows (offset, hex bytes,
ASCII gutter) over the file bytes without loading the entire file. A hex
window answer SHALL report the byte position of its first row (its byte
offset), so position presentation needs no client-side inference.

#### Scenario: Hex window at offset
- **WHEN** a file is opened in hex mode and a window is queried at a byte/row
  offset
- **THEN** the rows reflect the file bytes at that region

#### Scenario: Hex window reports its byte position
- **WHEN** a hex window is queried at a non-zero row offset
- **THEN** the answer's reported byte position equals the first row's offset

### Requirement: Image mode reports type and dimensions
Image mode SHALL detect common image formats via magic bytes (at least PNG and
JPEG; GIF/WebP when practical) and report format and pixel dimensions when
headers allow. Full decode polish is not required. For files at or under a
documented small-size threshold, the query MAY include raw preview bytes;
larger files MUST be metadata-only on the product path.

#### Scenario: PNG dimensions
- **WHEN** a minimal PNG fixture is opened in image (or auto) mode
- **THEN** the viewer reports PNG (or equivalent) and correct width/height

#### Scenario: Large image is metadata-only
- **WHEN** an image larger than the preview threshold is opened
- **THEN** format/dimensions are available and the product path does not
  require loading the entire image into a preview buffer

### Requirement: Best-effort syntax spans on text windows
The system SHALL provide best-effort syntax highlight spans (start/end/kind)
for a documented set of common extensions, derived from simple keyword or
regex rules applied to the current text window only. Missing or unknown
extensions MUST still return plain text rows without error; spans MAY be
omitted for those files.

#### Scenario: Known extension may include spans
- **WHEN** a `.rs` (or other supported) file window is queried
- **THEN** the result MAY include spans and MUST include the underlying text

#### Scenario: Unknown extension stays plain
- **WHEN** an unsupported extension is viewed as text
- **THEN** rows are returned without requiring spans

### Requirement: Mode switching and close
The system SHALL support switching an open session among text, hex, and image
modes when applicable, and closing the session to release the handle. Auto
open MUST prefer image when magic matches, otherwise text (or hex when an
explicit binary heuristic applies).

#### Scenario: Set mode to hex
- **WHEN** `view.set_mode` selects hex on an open session
- **THEN** subsequent window queries return hex rows

#### Scenario: Close clears session
- **WHEN** `view.close` runs
- **THEN** further viewer window queries fail or report no active viewer

### Requirement: helm-cli drives viewer end-to-end
`helm-cli` SHALL expose a viewer product path (dedicated `view` / `viewer`
subcommand and/or workspace `exec view.*`) that opens a path and prints or
queries a bounded window (text, hex, or image meta). A fixture-backed e2e
script MUST prove text windowing, hex mode, image meta, and large-file
bounded-buffer behaviour (FakeVfs or equivalent).

#### Scenario: CLI text view
- **WHEN** `helm-cli view` runs on a text fixture
- **THEN** expected line content appears in domain output / window query

#### Scenario: CLI hex view
- **WHEN** view runs with hex mode on a binary fixture
- **THEN** hex dump rows reflecting those bytes are available

#### Scenario: CLI image meta
- **WHEN** view runs on a PNG fixture
- **THEN** format and dimensions are reported

### Requirement: Workspace may hold a quick-view ViewerSession beside F3
The workspace SHALL allow an optional quick-view `ViewerSession` in addition
to the F3 internal viewer session. The quick-view session MUST use the same
streaming / bounded-buffer contract as the F3 viewer. The F3 session
lifecycle (`view.open` replaces prior F3 session; `view.close` clears F3)
MUST NOT clear the quick-view session, and vice versa.

#### Scenario: Two sessions coexist
- **WHEN** an F3 viewer session is open and quick view is enabled with a
  previewable cursor file
- **THEN** both sessions are independently queryable

#### Scenario: Closing F3 leaves quick view
- **WHEN** `view.close` runs while quick view is enabled
- **THEN** the quick-view session remains available for query

### Requirement: The viewer opens at the configured default mode

When `view.open` is dispatched without an explicit mode, the viewer SHALL open
in the configured default mode. An explicit mode on the command SHALL always
win over the configuration, so a caller that asks for hex gets hex regardless
of the setting.

The configurable set is `auto`, `text`, and `hex`. Image is a detection
outcome rather than a preference, so it is not a configurable default.

#### Scenario: The configured mode applies when none is supplied

- **WHEN** the default mode is configured as hex and `view.open` is dispatched
  with no mode
- **THEN** the session opens in hex mode

#### Scenario: An explicit mode wins over the configuration

- **WHEN** the default mode is configured as hex and `view.open` is dispatched
  asking for text
- **THEN** the session opens in text mode

#### Scenario: Absent configuration keeps automatic detection

- **WHEN** no default mode is configured and `view.open` is dispatched with no
  mode
- **THEN** the session resolves its mode by detection, as it did before this
  change

#### Scenario: Mode switching is unaffected

- **WHEN** a session opened at the configured default is switched to another
  mode
- **THEN** the switch takes effect for that session and the configured default
  is unchanged

