## MODIFIED Requirements

### Requirement: Best-effort syntax spans on text windows

The system SHALL provide best-effort syntax highlight spans (`start`/`end`/`kind`)
for a documented set of developer text file types, derived from window-local lexical
rules applied strictly to the current text window without full-file scanning.

File-type detection SHALL inspect the full filename, compound extensions, and —
when the filename has no recognized pattern — an optional leading shebang line read
during normal open, rather than only the substring after the last dot. The
documented set SHALL include at least:

- **Exact filenames and compound patterns**: `.env`, `.env.*`, `*.env`,
  `Dockerfile`, `Dockerfile.*`, `Makefile`, `GNUmakefile`, `Justfile`,
  `CMakeLists.txt`, `Cargo.lock`, `.gitignore`, `.dockerignore`, `.editorconfig`,
  `.npmrc`, and `CODEOWNERS`.
- **Config and data extensions**: `ini`, `cfg`, `conf`, `properties`, `toml`,
  `yaml`, `yml`, `json`, `jsonc`, `json5`, `jsonl`, `ndjson`, `xml`, `svg`,
  `plist`, `csv`, `tsv`, `md`, and `markdown`.
- **Web and UI extensions**: `js`, `mjs`, `cjs`, `jsx`, `ts`, `mts`, `cts`, `tsx`,
  `html`, `htm`, `css`, `scss`, `sass`, `less`, `vue`, `svelte`, `graphql`, and
  `gql`.
- **Systems and backend extensions**: `rs`, `py`, `pyi`, `go`, `c`, `h`, `cpp`,
  `hpp`, `cc`, `cxx`, `cs`, `java`, `kt`, `kts`, `swift`, `rb`, `php`, `lua`,
  `zig`, `sql`, and `proto`.
- **Shell, infrastructure, diff, and log extensions**: `sh`, `bash`, `zsh`,
  `fish`, `ps1`, `psm1`, `psd1`, `bat`, `cmd`, `tf`, `tfvars`, `hcl`, `nix`,
  `diff`, `patch`, and `log`.

Span kinds SHALL include at least `keyword`, `comment`, `string`, `number`,
`key`, `type`, and `operator`. Single-quoted and double-quoted strings SHALL be
supported where the format allows them, and `#` comments SHALL NOT mis-tag
fragments inside quoted strings, URLs, or hex colors. Missing or unknown file
types MUST still return plain text rows without error; spans MAY be omitted for
those files.

#### Scenario: Known extension may include spans
- **WHEN** a `.rs` (or other supported) file window is queried
- **THEN** the result MAY include spans and MUST include the underlying text

#### Scenario: Unknown extension stays plain
- **WHEN** an unsupported extension is viewed as text
- **THEN** rows are returned without requiring spans

#### Scenario: Numeric literals carry the number kind
- **WHEN** a supported-language window containing numeric literals is
  queried
- **THEN** those literals are covered by spans of the `number` kind

#### Scenario: A newly supported extension highlights
- **WHEN** a `.go` (or other newly documented) file window is queried
- **THEN** its keywords, comments, and strings are covered by spans of the
  matching kinds

#### Scenario: Dotenv and compound config filenames highlight with key and operator spans
- **WHEN** a `.env`, `.env.example`, or `env.production.example` window containing
  `# comment`, `PORT=4000`, `REQUIRE_EMAIL_VERIFICATION=true`, and
  `MONGO_URI=mongodb://127.0.0.1:27017/app` is queried
- **THEN** `# comment` is covered by a `comment` span, variable names are covered
  by `key` spans, `=` is covered by an `operator` span, `4000` by `number`,
  `true` by `keyword`, and `#` inside a quoted value or URL fragment is not
  mis-tagged as a comment

#### Scenario: Extensionless developer files and shebang scripts highlight
- **WHEN** `Dockerfile`, `Makefile`, or an extensionless script starting with
  `#!/usr/bin/env python3` is viewed as text
- **THEN** the file is matched to its language rules and returns syntax spans for
  its visible window

#### Scenario: Logs and diffs highlight without full-file loading
- **WHEN** a `.log` file containing timestamps and `ERROR`/`WARN`/`INFO` lines or
  a `.diff` file containing `@@`, `+`, and `-` lines is viewed at any window
  offset
- **THEN** only the requested window is scanned and severity/hunk/diff markers
  receive syntax spans

## ADDED Requirements

### Requirement: Viewer provides bounded formatted previews for developer config and data files

When viewing a readable file whose detected format is a key-value configuration
file (`.env`, `.env.*`, `*.env`, `.ini`, `.cfg`, `.conf`, `.properties`,
`.editorconfig`), JSON / JSONC (`.json`, `.jsonc`), or XML (`.xml`),
`ViewerSession` SHALL expose a bounded formatted preview alongside raw `Text` and
`Hex` modes:

- **Key-value preview**: parses up to a documented byte and entry cap into
  ordered sections and entries (preserving comment headings, section headers such
  as `[section]`, keys, raw values shown unmasked by default, and lightweight
  value kinds such as boolean, number, url, quoted string, or empty).
- **Formatted text preview (JSON / JSONC and XML)**: pretty-prints valid input up
  to a documented byte, line, and nesting cap into bounded formatted text lines
  with syntax spans, so minified or single-line JSON/XML becomes readable without
  mutating the file.
- **Fallback**: files exceeding the size or complexity cap, containing invalid
  UTF-8, or failing to parse MUST NOT panic and SHALL return a typed raw-text
  fallback reason so callers can show highlighted raw `Text` with a quiet notice.
- **Source code untouched**: ordinary source code files (such as `.rs`, `.ts`,
  `.py`, `Dockerfile`, `.sh`, `.sql`) and `.jsonl`/`.ndjson` files SHALL NOT be
  reformatted by this preview; they present syntax-highlighted raw `Text` with
  original 1:1 line numbers.

#### Scenario: Dotenv file returns a structured key-value preview
- **WHEN** a `.env` file with `#` comment groups, `KEY=value` pairs, blank
  values, and quoted values is opened and its key-value preview is queried
- **THEN** the preview returns ordered groups/entries preserving comments, keys,
  unmasked values, and detected value kinds

#### Scenario: Minified JSON returns pretty-printed highlighted lines
- **WHEN** a single-line minified `.json` file within the preview cap is opened
  and its formatted preview is queried
- **THEN** the preview returns multi-line indented JSON lines with syntax spans
  covering keys, strings, numbers, and keywords

#### Scenario: Minified XML returns pretty-printed highlighted lines
- **WHEN** a single-line `.xml` file within the preview cap is opened and its
  formatted preview is queried
- **THEN** the preview returns indented XML lines with syntax spans and without
  resolving external entities or DTDs

#### Scenario: Oversized or malformed config/data file falls back cleanly
- **WHEN** a `.json`, `.xml`, or `.env` file exceeds the preview byte cap or
  contains invalid syntax
- **THEN** the preview query returns a typed `raw-text` fallback reason and raw
  `Text` and `Hex` window queries remain usable without error
