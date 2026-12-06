# 0175. File colours: semantic slots, evaluated by core at window decoration

- **Status**: Accepted
- **Date**: 2026-12-06
- **Area**: Listing engine / frontend API / desktop and TUI theming / settings storage
- **Related**: [ADR-0002](0002-bounded-api-list-window.md) (bounded windows), [ADR-0169](0169-git-markers-ride-listing-windows-as-optional-late-data.md) (Git markers on windows), [archived change](../../openspec/changes/archive/2026-12-06-file-color-rules/proposal.md)

## Context

Total Commander users expect "define colours by file type": names coloured by pattern, size, age and attributes. Helm has three frontends (desktop, TUI, `helm-cli`) and bounded listing windows (P1). If each frontend matched rules itself, they would disagree. They would also need full listings or extra metadata reads, and raw RGB values would break the theme contrast gate. Rules are also an ordered, id-keyed collection, which doesn't fit the one-field-per-key `settings.toml` model.

## Decision

**Core evaluates file colour rules once, at window decoration, and frontends only render a semantic slot.**

- **Store:** a separate, versioned `file-colors.toml`, holding ordered `[[rule]]` tables and capped at 64 KiB, 128 rules and 256 whole-name patterns. Saves are atomic under the store lock and fenced by a content revision: a stale save is a typed conflict, never a silent overwrite. A broken file never blocks browsing. Core runs with no rules, reports `load_failed`, and overwrites the file only on an explicit replace.
- **Rules:** a rule's conditions (name patterns or extensions, kind, hidden, attributes, size range, age) must all hold, and the first enabled match wins.
- **Attributes:** readonly, system and executable are tri-state, filled only from data the listing already holds: Windows directory bits, the Unix mode from the existing `lstat`, and SFTP `readdir` permissions. Archives leave them unknown. An unknown attribute matches neither `true` nor `false`.
- **Evaluation:** `query_list_window` and the find-results window colour only the rows they return. This costs no provider I/O and no enumeration, and the parent row is never coloured. Rows carry `Row.file_color { slot, rule_id }`.
- **Time:** age uses one wall-clock sample per window. Core adds `WindowResult.file_colors_recheck_at`, rounded up to the minute, and has no timer. Each frontend re-queries a pane at most once per deadline. A pane holding a settled remote window still observes connection loss through `Workspace::poll_live_remote_recovery`, without reading rows.
- **Slots:** nine semantic slots (`red` … `pink`, `muted`). Each theme maps them to `--file-color-<slot>` tokens held to 4.5:1 by the contrast gate. The TUI maps them to truecolor values checked against those tokens, or to named terminal colours. No raw colours are stored.
- **Precedence:** text colour is decided in this order: selection, Git-ignored dimming (when enabled), the rule slot, then the kind default. Opacity states compose on top. The cursor, Git markers, badges and icons are never recoloured.
- **Editing:** every editor goes through `Query::FileColorRules`, `Query::FileColorPreview` (draft over the current window, ≤ 200 rows, no I/O) and `Command::SetFileColorRules { expected_revision, dry_run }`, which emits `FileColorsChanged`. That includes `helm-cli colors`, the desktop Settings → File colours section and the TUI screen.

## Alternatives considered

- **Frontend evaluation**, with each UI matching rules on its own rows. This was rejected: three implementations would drift, `helm-cli` couldn't prove behaviour (P2), and attribute data would need extra reads.
- **Colouring during enumeration, stored in the listing table.** This was rejected: it costs O(entries) work on every rules edit and stores a time-dependent result that goes stale.
- **Raw RGB colours per rule, as Total Commander does.** This was rejected because no colour could be held to contrast across themes and the terminal. Slots keep the theme in control, and Total Commander `wincmd.ini` import is deferred.
- **Rules as an array in `settings.toml`.** This was rejected because it breaks `settings set FIELD VALUE` and makes rule saves race unrelated settings writes.
- **Periodic refresh timers for age rules.** This was rejected because one deadline per window does the same work without idle polling.

## Consequences

### Positive

- All frontends show the same colours, and `helm-cli ls --json` is the test oracle.
- Cost scales with the window (≤ 200 rows): the `file-colors-window` bench case runs a 200-row window against 128 rules in about 1.7 ms, against a 5 ms budget.
- Themes and terminals stay readable. Adding a theme means adding nine tokens.

### Negative

- Rules cannot use arbitrary colours, and users migrating from Total Commander must pick the nearest slot.
- Attribute rules are platform-dependent. Executable is unknown on Windows, so attribute rules there never match on executable.
- Frontends must honour `file_colors_recheck_at` and keep recovery observation alive while reusing a window.

### Neutral

- The new API surface is two queries, one command and one event, and the public schema snapshot is updated.

## References

- Specs: `openspec/specs/file-color-rules/spec.md`, plus the deltas in `vfs-provider`, `listing-engine`, `frontend-api`, `helm-cli-ls`, `helm-tui`, `file-panel`, `desktop-theming` and `desktop-config-ui`.
- Design: `openspec/changes/archive/2026-12-06-file-color-rules/design.md`, Decisions 1–10.
- Approved mockup: `design/workspace-refresh/FILE-COLORS.md`.
