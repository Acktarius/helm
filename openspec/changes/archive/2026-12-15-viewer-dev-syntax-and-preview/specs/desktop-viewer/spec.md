## ADDED Requirements

### Requirement: Desktop viewer styles expanded syntax kinds and renders formatted developer previews

The desktop F3 viewer and `Ctrl+Q` Quick View SHALL style every core-reported
syntax span kind (`keyword`, `comment`, `string`, `number`, `key`, `type`, and
`operator`) using semantic CSS theme tokens in every shipped theme (dark, light,
system, and Night Helm).

In `Preview` (`Auto`) mode, the shared preview surface SHALL render core's
structured key-value preview for `.env`/INI/properties files (with clear visual
separation between section/comment headings, keys, and typed values) and core's
bounded pretty-printed preview for JSON/JSONC and XML files (with syntax span
styling). When core reports a `raw-text` fallback reason, the surface SHALL show
a quiet fallback notice and display the syntax-highlighted raw `Text` view.
Switching to `Text` or `Hex` SHALL always display the raw unmodified file.

#### Scenario: Dotenv renders structured preview in Auto and highlighted raw lines in Text
- **WHEN** the user views `.env` in Quick View or F3 in `Preview` mode and then
  switches to `Text` mode
- **THEN** `Preview` displays the structured key-value sections/entries with
  unmasked values, and `Text` displays the raw lines with `key`, `operator`,
  `comment`, `string`, `number`, and `keyword` token styling

#### Scenario: Expanded syntax tokens are themed across all desktop themes
- **WHEN** a developer file emitting `key`, `type`, and `operator` spans is
  rendered under dark, light, system, or Night Helm themes
- **THEN** each span kind resolves to a defined theme token with legible contrast
  rather than falling back to unstyled text

#### Scenario: Oversized JSON falls back to highlighted Text with a notice
- **WHEN** the user opens a `.json` file whose formatted preview returns a
  `raw-text` fallback reason
- **THEN** the viewer displays the fallback notice and renders the syntax-
  highlighted streaming `Text` window without crashing or blanking
