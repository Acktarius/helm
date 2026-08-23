# internal-viewer delta: first-class-file-preview

## MODIFIED Requirements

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
