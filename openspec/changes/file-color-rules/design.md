## Context

See `proposal.md` (Why) and `docs/roadmap.md` §8. Today rows are styled only by kind: `.row--dir`, `.row--file` and `.row--symlink` in the desktop, and kind roles in the TUI. Listing windows are bounded (ADR-0002). The listing table holds names, sizes, mtimes and flags in columns. The workspace layer already adds per-tab state (selection, cursor, pending cut) to window rows before they cross the API. Provider `Metadata` carries `file_type`, `is_hidden`, `size`, `mtime` and optional object identity. The Windows local provider reads full directory records whose attribute bits are already in memory. The Unix local provider already takes one `lstat` per entry. SFTP `readdir` returns permissions with each name. The desktop contrast gate (`scripts/check-contrast.mjs`) parses `tokens.css` per theme and enforces 4.5:1 for body text.

## Goals / Non-Goals

**Goals:**
- Ordered, reviewable rules in a typed TOML store with an example file and fail-fast validation that names the rule, the field and a fix.
- Zero extra I/O and work bounded by the window (P1). Rule evaluation cost depends on the rows returned and the size of the rule set, never on directory size.
- One evaluation in core, seen identically by desktop, TUI and `helm-cli` (P2).
- Colours that stay readable in every theme, and never hide selection, cursor, pending-cut or Git state.
- Age-based colours that stay correct without periodic repaint.

**Non-Goals:**
- Raw hex or RGB colours in rules or on the wire. Per-rule custom colours are deferred; slots keep themes and contrast enforceable.
- Content, plugin, checksum or Git-status conditions. Directory recursive-size conditions.
- Background fills, bold or italic, icon tinting, or colouring of the Size and Modified cells.
- Sort, filter or select by colour. A "select files matching rule" command is a possible follow-up.
- Per-folder or per-project rule sets. Live reload when another process edits the file.
- Import of TC `[Colors]` from `wincmd.ini` (deferred, see Decision 9).

## Decisions

1. **A separate `file-colors.toml` store, not a section of `settings.toml`.**
   - *Rationale:* Rules are an ordered collection with ids, like keymap overrides and the hotlist, which have their own files. `settings.toml` holds flat typed fields set with `settings set FIELD VALUE`. A separate file can be shared or committed as a unit and reviewed in a diff. It has `version = 1`, `[[rule]]` tables in evaluation order, a size limit (64 KiB), and its schema lives next to the loader. Saves reuse `atomic_file` and the store lock. Each loaded file gets a revision (content hash). A save whose expected revision no longer matches the file on disk is refused with a typed conflict rather than silently overwriting another process's edit.
   - *Alternative rejected:* an array in `settings.toml` breaks the one-field-per-key CLI model, and rule edits would race unrelated settings writes.

2. **Rule shape: optional conditions that must all hold, first enabled match wins.**
   ```toml
   [[rule]]
   id = "archives"            # [a-z0-9-]{1,40}, unique
   name = "Archives"
   color = "orange"           # palette slot
   enabled = true             # default true
   names = ["*.tar.gz"]       # whole-name glob (* ?), case-insensitive
   extensions = ["zip", "7z"] # last non-leading-dot suffix, as the Ext column
   kind = "file"              # file | dir | symlink; absent = any
   hidden = true              # each attribute: absent = don't care
   readonly = true
   system = true
   executable = true
   min_size = "100 MiB"       # size >= min (files only)
   max_size = "1 GiB"         # size <  max (files only)
   newer_than = "1h"          # 0 <= age <  value
   older_than = "30d"         # age >= value
   ```
   - The name condition matches when any `names` glob or any `extensions` entry matches. A pattern without wildcards is an exact, case-insensitive whole-name match. This differs from the quick filter, which treats such a pattern as a substring, because rules describe types, not searches. Matching reuses `name_filter`'s whole-name glob.
   - Size units are `B`, `KB`/`MB`/`GB`/`TB` (1000) and `KiB`/`MiB`/`GiB`/`TiB` (1024). Size conditions never match directories, symlinks or the parent entry: a directory's raw size is meaningless, and its computed total is transient.
   - Age units are `m`, `h`, `d` and `w`, from 1 minute to 3650 days. Seconds are refused, so a colour cannot change more often than once a minute. Months and years are refused as ambiguous.
   - Validation fails fast with a fix: an unknown slot lists the valid slots; an empty range (`newer_than` ≤ `older_than`, `min_size` ≥ `max_size`) says which bound to change; a rule with no conditions is allowed only as the last rule ("colour everything else"), and anywhere else it is refused because it hides every later rule.
   - Limits: at most 128 rules and 256 name patterns across all rules, each pattern at most 255 characters. Extensions compile into one hash set per rule.

3. **Nine semantic slots, resolved per theme.** `red`, `orange`, `yellow`, `green`, `teal`, `blue`, `purple`, `pink` and `muted`. Core and the wire carry only the slot enum. Each desktop theme block (base dark, Night Helm, both light declarations) defines `--file-color-<slot>`. The contrast gate enforces 4.5:1 for each slot against `surface-base` and `row-hover` in every theme, and light-block parity covers the new roles. Values derive from the approved workspace-refresh palette under VISUAL-CONTRACT.md, keeping hues distinct from the brass cursor and the blue selection fill.
   - *Alternative rejected:* hex in rules (as in TC or `LS_COLORS`). It cannot be contrast-checked per theme, and a colour picked for a dark theme becomes unreadable in Daylight.

4. **Evaluation happens at window decoration, over returned rows only.** `Workspace::query_list_window` (and the find-results window path) evaluates the compiled rule set for each returned content row after the table produces the window, alongside selection and pending-cut decoration. Inputs are only what the table holds: display name, kind, size, mtime, `is_hidden` and the attribute bits. The parent entry is never evaluated. Sort, filter, enumeration and watch patching never evaluate rules. Each rule-set evaluation increments a test-visible counter, and tests assert that counts equal the returned content rows for a 10-entry and a 100k-entry listing at the same window size. A `helm-cli bench` case measures a 200-row window against the largest valid rule set, with its budget recorded in `docs/benchmarks.md`.
   - *Alternative rejected:* storing a colour column computed at enumeration. That evaluates every entry (P1 violation), goes stale with age rules, and must be rebuilt on every rule edit.

5. **Attributes are tri-state and come only from data already fetched.** `Metadata.attributes: EntryAttributes { readonly, system, executable }`, each `Option<bool>`.

   | Provider | readonly | system | executable |
   | --- | --- | --- | --- |
   | Local, Windows bulk record or `read_dir` fallback | `FILE_ATTRIBUTE_READONLY` | `FILE_ATTRIBUTE_SYSTEM` | unknown |
   | Local, Unix (`lstat` already taken) | no write bit in `mode & 0o222` | unknown | files with any `0o111` bit |
   | SFTP (`readdir` permissions, when present) | as Unix | unknown | as Unix |
   | Archive, FakeVfs (undeclared) | unknown | unknown | unknown |

   Unknown never matches `true` or `false`. The UI and docs say so ("Executable is not known on Windows; use an extension rule for `.exe`"). On Unix, read-only reflects mode bits only, not ACLs or a read-only mount; this is stated as a limit. The table stores the bits packed into one extra byte per entry (about 100 KB per 100k entries).

6. **Age uses the wall clock, sampled once per window, with a recheck deadline instead of timers.** Core reads `WallClock::now_unix_seconds()` once per window query. That is the same seam `find` uses, and tests inject a stepped clock. Age is `now - mtime`, clamped to 0 for future mtimes, so a future-dated file counts as new. An unknown mtime never matches an age condition. For the returned rows, core computes the earliest future time at which any age condition of a rule up to and including that row's deciding rule would change outcome, rounds it up to the next whole minute, and reports it as `file_colors_recheck_at`. It is absent when no returned row depends on age. Frontends keep at most one pending re-query per pane, armed for that time and replaced or cleared on every new window, navigation or unmount. The re-query is the ordinary `ListWindow`, and unchanged rows do not re-render. When the window is not re-queried (hidden pane, minimized window), colours update on the next query.
   - *Alternative rejected:* a periodic refresh tick per pane. It repaints when nothing changed, and it scales with the number of panes, not with actual boundaries.

7. **Precedence is one rule set for text colour; other states use other channels.** Name and extension text colour, highest first: selection text (including the soft-selection variant), Git ignored dimming when `vcs.git_dim_ignored` is on, the rule slot, then the kind default. Opacity states (hidden 0.6, pending cut 0.55) apply on top of whichever colour wins. The cursor outline or bar, the selection fill, Git markers, the pending-cut badge and icons are never recoloured by rules. The TUI follows the same order. In monochrome or no-colour terminals, rule colours are simply absent. They carry no state that needs a marker.

8. **Editing goes through core, with a preview over the real visible window.** `Query::FileColorRules` returns the rules, the revision, the load status (`missing`, `loaded`, `load_failed { path, message }`) and the limits. `Command::SetFileColorRules { expected_revision, rules, dry_run }` replaces the ordered list atomically. It runs the loader's validation, so the UI cannot save what the loader would reject. On success it emits `FileColorsChanged { revision }`; with `dry_run` it reports the result and writes nothing. `Query::FileColorPreview { rules, tab, offset, len }` evaluates a draft rule set against a tab's current window (len ≤ 200, no enumeration, no I/O) and returns validation issues. The desktop and TUI editors, and `helm-cli colors preview`, all use it. A broken file never blocks browsing: core runs with no rules, reports `load_failed`, shows one notice, and refuses to save over the file until the user explicitly chooses **Replace with my edits**. Settings never silently reset.

9. **TC import is deferred.** TC's `[Colors]` section stores `ColorFilterN` masks (sometimes references to saved search templates with attribute, size and date criteria) and `ColorFilterNColor` as BGR integers. Mapping to slots would need a nearest-hue choice the user did not make, and template references need TC's search store. `docs/tc-migration.md` documents the manual mapping. A follow-up could add `helm-cli colors import --from tc --dry-run`, which maps by nearest hue and lists unmappable filters.

10. **Interplay with in-flight changes.** `git-status-badges`: markers keep their own cell and colours, and ignored dimming outranks rule colour (Decision 7). `thumbnails-and-custom-columns`: thumbnail captions use `Row.file_color` unchanged. Its lazy `Attributes/Mode` column is a separate on-demand enrichment, and it may reuse these cheap bits where they are known.

## Risks / Trade-offs

- [`cloud-storage-access` also modifies `vfs-provider` "Metadata carries file type and hidden flag" (adding `availability`)] → Whichever change archives second rebases its MODIFIED text onto the other's, keeping both `availability` and the attribute flags.
- [Worst-case rule sets slow window queries] → Hard limits (128 rules, 256 patterns), precompiled matchers and extension hash sets, a bench case with a recorded budget, and work-count tests.
- [Nine slots feel limiting to users who want exact TC colours] → Slots keep every theme readable and contrast-gated. Custom per-theme slot values can be a later, contrast-checked extension without changing rules.
- [Hidden-row opacity lowers rule-colour contrast] → This is the existing hidden-row treatment, applied the same way to kind colours. Its policy is unchanged and not broadened by this change, and it is noted in the user guide.
- [Attributes differ by platform and provider] → Tri-state with "unknown never matches", a documented truth table, and UI hints next to each attribute condition.
- [Recheck deadline missed while a pane is not re-queried] → Colours are recomputed on the next query. At most one pending timer per pane bounds cost; no catch-up storm.
- [Another process edits `file-colors.toml` while the desktop runs] → Revision fence refuses blind overwrites. The section offers **Reload from file**. No file watcher in this change.
- [Unix read-only from mode bits disagrees with real writability (ACLs, read-only mounts)] → Documented limit. The rule describes mode bits, not a permission check.
