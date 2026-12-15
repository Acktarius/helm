## ADDED Requirements

### Requirement: Terminal viewer styles core syntax spans and renders formatted developer previews

The TUI F3 viewer and Quick View SHALL style visible text lines using core-reported
syntax spans (`keyword`, `comment`, `string`, `number`, `key`, `type`, and
`operator`) mapped to terminal-safe theme roles while preserving search-match
highlight precedence and cell-accurate horizontal clipping.

In `Auto` preview mode, the TUI SHALL render core's structured key-value preview
and bounded formatted JSON/JSONC and XML previews in terminal-portable lines,
falling back to syntax-highlighted raw `Text` with the fallback reason when core
reports `raw-text`, and allowing mode switching to raw `Text` or `Hex` through
the shared viewer commands.

#### Scenario: TUI text view applies syntax spans without overriding search matches
- **WHEN** the TUI views a `.env` or `.rs` file with active search matches
- **THEN** non-matched tokens use their mapped syntax roles, active and inactive
  search matches retain match styling precedence, and horizontal scrolling clips
  cleanly by terminal cell width

#### Scenario: TUI renders structured key-value and formatted JSON previews
- **WHEN** the TUI opens `.env` or a minified `.json` file in `Auto` mode
- **THEN** the TUI renders the structured key-value entries or pretty-printed
  JSON lines, and pressing `t` switches to raw `Text` via `view.set_mode`
