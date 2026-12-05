## Why

Total Commander users rely on "Define colors by file type" (Configuration → Colors) to see archives, programs, temporary files or recently changed files at a glance. Directory Opus (labels and label filters), XYplorer (color filters), Far Manager and Midnight Commander (file highlighting) and yazi/lf (`LS_COLORS`) all offer the same thing. Helm styles rows only by entry kind (file, folder, link) in `file-panel` and `desktop-theming`, so a migrating user loses a visual habit they use every minute (December 2026 competitor review, `docs/roadmap.md` §8).

## What Changes

- **Ordered colour rules in a structured store:** a new `file-colors.toml` (versioned, schema next to its loader in `helm-core`, checked-in `file-colors.toml.example`, fail-fast loading that names the rule, the field and a fix). Each rule has a stable id, a name, an on/off switch, one colour and conditions. Conditions are optional and all must hold: name globs or extensions, entry kind, attributes (hidden, read-only, system, executable, each only where the provider knows it), a size range and a relative modified age (`newer_than = "1h"`, `older_than = "30d"`). The first enabled rule that matches decides the colour. With no rules (the default), nothing changes.
- **Semantic colour slots, not hex:** a rule names one of nine palette slots (`red`, `orange`, `yellow`, `green`, `teal`, `blue`, `purple`, `pink`, `muted`). Core never stores or sends raw colour values. Each desktop theme defines one token per slot, checked by the existing contrast gate. The TUI maps slots to truecolor roles or named terminal colours.
- **Evaluated in core, only for the requested window, from loaded metadata:** core evaluates rules while it builds a `ListWindow` result, for the returned rows only, using the name, kind, size, mtime and attribute bits the listing already holds. Evaluation adds no provider calls and runs no per-directory pass. Each row reports `file_color { slot, rule_id }`. A window that contains age-dependent rows also reports one `file_colors_recheck_at` time, so frontends re-query once when a colour could change instead of running a repaint timer.
- **Cheap attributes ride with enumeration:** `Metadata` gains read-only, system and executable flags with three states (yes, no, unknown). Providers fill them only from data their listing call already returns: the Windows directory record's attribute bits, the Unix `lstat` mode Helm already takes per entry, and SFTP `readdir` permissions. Anything else is unknown, and unknown never matches a condition.
- **Defined precedence with other row states:** selection text wins over a rule colour. Git "dim ignored" (from `git-status-badges`) wins over a rule colour. A rule colour wins over the kind default. Opacity states (hidden, pending cut) and the cursor outline compose with whichever colour wins. Rules colour only the name and extension text, never icons, Git markers, fills or outlines.
- **Every surface:** a desktop **File colours** Settings section and a TUI equivalent, each with an ordered list, keyboard reordering, an edit form, validation messages that suggest a fix, a live preview against the active pane's visible rows, an empty state with suggested rules, and reset. A new `helm-cli colors` command group (`list`, `add`, `edit`, `move`, `enable`, `disable`, `remove`, `reset`, `check`, `preview`) has `--json` output and `--dry-run`. `helm-cli ls` gains `--json`, and its rows carry `file_color`.
- **Deferred:** import of TC `[Colors]` settings from `wincmd.ini` (TC stores raw RGB values and saved-search references, so mapping them to slots loses information), content- or plugin-based conditions, Git-status conditions, calendar ages ("today"), directory-size conditions, background or icon colouring, and sorting, filtering or selecting by colour.

## Capabilities

### New Capabilities

- `file-color-rules`: Rule schema, store, loader and validation; first-match evaluation over bounded windows with a wall-clock seam and a recheck deadline; palette slot vocabulary; headless `helm-cli colors` management, preview and dry run.

### Modified Capabilities

- `vfs-provider`: `Metadata` carries tri-state read-only, system and executable attributes, filled only from data already obtained by listing.
- `fake-vfs-harness`: Fixtures (builder and TOML) can declare those attributes; undeclared attributes stay unknown.
- `listing-engine`: The listing table keeps attribute bits next to its existing flags. Keeping them adds no provider work, and sort and filter ignore them.
- `frontend-api`: Additive `Row.file_color`, `WindowResult.file_colors_recheck_at`, `Query::FileColorRules`, `Query::FileColorPreview`, `Command::SetFileColorRules` (with revision fence and dry run), typed validation errors and the `FileColorsChanged` invalidation event. Snapshots are updated.
- `file-panel`: Desktop rows render the slot on name and extension text with the defined precedence. Panes re-query once at the recheck time, with no row motion.
- `desktop-theming`: Each theme defines `--file-color-<slot>` role tokens that pass the contrast gate on listing surfaces.
- `desktop-config-ui`: Settings adds a **File colours** section, and Settings search covers it.
- `helm-tui`: Terminal rows render slot colours (truecolor or named fallback), and terminal Settings edits rules through the same core validation.
- `helm-cli-ls`: `ls --json` prints the bounded window as JSON, including `file_color`, still without the parent entry.

## Impact

- `crates/helm-vfs`: `Metadata` attribute field; local (Windows bulk record, standard fallback, Unix `lstat` mode) and SFTP providers fill it; archive provider reports unknown.
- `crates/helm-testkit`: builder and TOML fixture attribute fields.
- `crates/helm-core`: listing table attribute column; `file_colors` module (schema, loader, validation, compiled rule set, evaluator, store with atomic save and store lock); window decoration in `Workspace::query_list_window` and find-results windows; `WallClock` injection; `file-colors.toml.example`.
- `crates/helm-api`: additive types, queries, command, event; insta snapshot bump.
- `apps/helm-cli`: `colors` subcommands, `ls --json`, `--file-colors-store` override, integration tests, `bench` case for worst-case rule sets.
- `apps/helm-desktop`: slot tokens in `tokens.css` for every theme, contrast-gate pairs, row attribute plus CSS, a single recheck timeout per pane, File colours section and editor, regenerated API types.
- `apps/helm-tui`: slot to terminal colour mapping, recheck handling, File colours settings screen.
- No new dependencies. Glob matching reuses `name_filter`, and size and age parsing are local code.
- Docs: `docs/user-guide.md` (File colours), `docs/tc-migration.md` (mapping from "Define colors by file type", deferred import), `docs/agent-settings-guide.md` (file table and common requests), `docs/benchmarks.md` (new bench case), `docs/roadmap.md` (§8 entry status).
- Coordination: `git-status-badges` (precedence with markers and ignored dimming), `thumbnails-and-custom-columns` (thumbnail captions use the same row field; its lazy `Attributes/Mode` column may reuse the cheap attribute bits but stays separate).

## Decision record

This change is recorded as ADR-0175 (docs/adr/0175-file-colours-semantic-slots-and-core-window-decoration.md).
