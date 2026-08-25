## MODIFIED Requirements

### Requirement: Best-effort syntax spans on text windows

The system SHALL provide best-effort syntax highlight spans (start/end/kind)
for a documented set of common extensions, derived from simple keyword or
regex rules applied to the current text window only. The documented set
SHALL include at least: rs, py, js, ts, json, toml, md/markdown, c, h, cpp,
hpp, go, java, rb, sh, yaml/yml, html/htm, css, xml, and sql. Span kinds
SHALL include at least keyword, comment, string, and number, where the
number kind marks numeric literals. Missing or unknown extensions MUST
still return plain text rows without error; spans MAY be omitted for those
files.

#### Scenario: Known extension may include spans
- **WHEN** a `.rs` (or other supported) file window is queried
- **THEN** the result MAY include spans and MUST include the underlying text

#### Scenario: Unknown extension stays plain
- **WHEN** an unsupported extension is viewed as text
- **THEN** rows are returned without requiring spans

#### Scenario: Numeric literals carry the number kind
- **WHEN** a supported-language window containing numeric literals is
  queried
- **THEN** those literals are covered by spans of the number kind

#### Scenario: A newly supported extension highlights
- **WHEN** a `.go` (or other newly documented) file window is queried
- **THEN** its keywords, comments, and strings are covered by spans of the
  matching kinds

## ADDED Requirements

### Requirement: View answers report a detected document kind

The viewer SHALL detect, from a curated extension list (at least: pdf, doc,
docx, xls, xlsx, ppt, pptx, odt, ods, odp, epub), that an opened path is a
known system-document format, and view answers (both the F3 view and
quick-view queries) SHALL report the detected kind as a stable identifier
alongside the existing fields. Detection SHALL NOT read file content beyond
the session's normal open, SHALL NOT change mode resolution or the
configured-default-mode behavior, and paths outside the list SHALL report
no document kind.

#### Scenario: PDF answers carry the kind
- **WHEN** a `.pdf` file is opened via auto mode and a window is queried
- **THEN** the answer reports the pdf document kind and the session's mode
  remains what detection resolved

#### Scenario: Ordinary files report no kind
- **WHEN** a `.txt` file is opened and a window is queried
- **THEN** the answer reports no document kind
