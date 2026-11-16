## Context

See proposal.md for motivation. What exists today, read from the code:

- `crates/helm-core/src/hotlist_store.rs` is the v1 store. It is name-keyed and upsert-only. Writes go to one `.tmp` sibling followed by a rename. `crates/helm-core/src/workspace/hotlist.rs` overwrites entries by name. `hotlist.toml.example` is v1.
- The CLI prints `hotlist: {json}` records for `query hotlist` and takes `--hotlist-store`.
- Its `settings` subcommand already uses a short-lived workspace to reach the wire surface without a desktop (`run_settings_show`).
- Multi-rename sets the registry precedent of a preview/apply/undo command triple: `file.multi_rename.preview|apply|undo` plus `Query::MultiRenamePreview`.
- The TUI resolves `HELM_HOTLIST_FILE` in `apps/helm-tui/src/hotlist_file.rs`.
- The desktop has no native file-dialog plugin.
- `quick-xml` 0.41 is already a direct dependency of `helm-platform` (WS-Discovery).
- `windows` 0.61 is already enabled with `Win32_UI_Shell` and `Win32_System_Com`.
- `blake3` is a workspace dependency used by `helm-vfs`.

8b (`workspace-favorites-navigation`) will add the model this change builds on:

- the v2 store with stable IDs, one-level groups, unique aliases, quick-key slots 1–9, a revision, the cross-process transaction lock and a bounded Undo token;
- paged favorites and folder queries;
- bounded local path completion and shared explicit-path parsing;
- pick-only resolution;
- remote favorites by saved-connection ID plus provider-relative path.

None of these is in `openspec/specs/` yet, so every delta here is ADDED. Each one builds on 8b's contracts and does not restate them. Order 9 owns the TUI favorites picker and manager.

The foreign formats were checked against their sources:

- **Total Commander.** `[DirMenu]` uses `menuN` (label; `-` separator, `-Name` opens a submenu, `--` closes one), `cmdN` (`cd <path>` or a command) and `pathN` (target-panel path). TC ini files are either UTF-16LE with a byte-order mark, or ANSI files in which individual values that ANSI cannot represent are UTF-8 prefixed with `EF BB BF`.
- **Double Commander.** `uhotdir.pas` stores `DirectoryHotList/HotDir` elements with `Name`, `Path`, `Target`, `PathSort` and `TargetSort` attributes. It uses the same `-`/`--`/`-Name` markers, and treats a `Path` beginning with `cm_` as a command.
- **Explorer Quick Access.** The shell folder `shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}` mixes pinned and frequent folders. Windows tells them apart only through context-menu verbs (`unpinfromhome`/`removefromhome`), undocumented properties, or the undocumented `f01b4d95cf55d32a.automaticDestinations-ms` file.
- **GTK bookmarks.** One line per bookmark: a URI, then an optional space and label.
- **Finder.** The sidebar list is an undocumented `.sfl2`/`.sfl3` archive. The `LSSharedFileList` API that reads it is deprecated.

## Goals / Non-Goals

**Goals:**

- One shared implementation of parsing, preview and apply, driven identically from CLI, desktop and (through the CLI) TUI users.
- Hostile or malformed sources are bounded and never partially applied.
- A dry run is exact. It classifies every entry and shows what happened to it.
- Import only adds favorites and can be undone in one step.
- Export is portable between machines and carries no secrets or machine identities.

**Non-Goals:**

- Store schema changes of our own.
- Keeping favorites in sync with other file managers over time.
- Pin-state heuristics for Explorer.
- Editing other applications' files.
- A terminal wizard.
- Promising round-trip fidelity for foreign formats.

## Decisions

### 1. One interchange module in core, OS enumeration behind a platform probe

`helm-core` gets an interchange module.

- Its parsers are pure functions from `(bytes, options)` to candidates, with no I/O.
- A bounded reader reads at most the bound plus one byte.
- Classification runs against a store snapshot and a saved-connections snapshot.
- Apply goes through 8b's store transaction.
- The export writers produce bytes, and a bounded atomic file writer publishes them.

The Explorer source is a `helm-platform` probe trait. The Windows implementation sits behind `#[cfg(target_os)]`, the only crate where that is allowed, and a fake is used in tests, following the `DiscoveryProbe`/`FakeDiscovery` pattern. `helm-core` takes `quick-xml` from the lockfile by moving its version pin to `[workspace.dependencies]`, and takes workspace `blake3` for source digests. Neither is a new crate.

Alternative: parse in each frontend, or in `helm-platform`. Rejected. Frontend parsing would duplicate rules and break P2. The formats are not OS integration, and their tests belong with the store logic they feed.

### 2. A candidate model with deterministic, bound previews

Each parser emits source entries. Shared classification then turns them into candidates.

- **Candidate ID.** Derived from the source position (`menu12`, `hotdir7`, `line5`, `item3`, `favorite9`).
- **Ambiguity details.** Candidate observations carry a matching-connection count. `FavoritesImportConnectionMatches` reads the complete immutable matching-ID set through separate default-50/max-200 windows. This keeps candidate-page allocation independent of repeated large match sets and retains access to every ID. Repeated numeric source reports are aggregated with exact totals; remaining reports obey the existing 10,000-item response bound.
- **Status.** Exactly one of the statuses listed in the spec.
- **Proposed record.** Label, group name, typed target or pair/dynamic variant, and quick-key slot.
- **Notes.** A typed list.
- **Selectable / selected flags.**

A preview records the blake3 digest of the source bytes (for Explorer, of the enumerated item list), the store revision, the connections revision and the options. Classification uses 8b's typed target identity to detect already-saved targets. It never canonicalizes paths or probes the disk (P1).

The workspace keeps **one** pending preview (≤ 10,000 candidates). Computing it runs off the workspace critical lock, like 8b's completion. Its generation is invalidated when a new preview starts, on cancel, or when the workspace closes.

The one-shot CLI computes and applies in one process. It binds to an earlier dry run with `--expect-digest` and `--expect-revision`.

Alternative: stateless re-parse at apply only. Rejected for the desktop because Explorer enumeration is not repeatable and a user's selections must refer to exactly what they saw. The digest binding gives the CLI the same guarantee.

### 3. Apply is append-only, one transaction, one Undo

Apply runs inside 8b's transaction under the store lock.

1. Reload.
2. Compare the expected revision.
3. Re-check alias and slot ownership.
4. Append selected new records after existing favorites in source order, and needed groups after existing groups.
5. Validate the whole document against 8b's limits: 10,000 favorites, 256 groups, 256-byte labels, 64-byte aliases, 64 KiB targets, 16 MiB file.
6. Publish once.

The Undo record lists the created favorite and group IDs, at most 10,000 plus 256. It is checked against the resulting revision, so the whole import reverses in one step or reports a conflict. If 8b's Undo holds only a single-record inverse, this change extends it to a bounded batch inverse; task 1.1 confirms which.

A stale revision returns a conflict. The desktop then recomputes the preview automatically and keeps selections by candidate ID where each is still selectable.

Alternatives:

- Merging into existing records (renaming, regrouping, replacing targets). Rejected: an import must never rewrite the user's own data.
- Adding records one by one. Rejected: it creates N revisions and N Undo steps, and partial failure leaves half an import.

The one-shot CLI has no cross-process Undo, because 8b's Undo lives in the workspace. It prints the created IDs so they can be removed with 8b's remove-by-ID command. The directive session and the desktop do have Undo.

### 4. Nesting flattens to the outermost submenu

- Top-level entries are ungrouped.
- An entry inside submenus goes into the group named after its outermost submenu.
- Deeper submenu names become a label prefix joined by ` › ` (for example `Client A › src`). A prefix that would exceed 256 bytes is shortened from the left with `…`, keeping the entry's own label.
- Group names are compared with 8b's alias case-insensitivity rule, so an imported `Work` joins an existing `work`.
- Unbalanced `--` at top level is ignored. Submenus left open at the end of the file are closed with a note, matching Double Commander's importer.

Alternatives:

- Innermost submenu as the group. Rejected: it scatters a user's top-level categories into many small groups.
- The full path as the group name (`Work › Client A`). Rejected: it multiplies groups toward the 256 limit and recreates nesting in names.
- Dropping deeper names. Rejected: information would be lost silently.

### 5. Accelerators become quick keys only when unambiguous

`&x` marks an accelerator and `&&` is a literal `&`. Markers are removed from labels.

8b slots are 1–9, and F2 derives quick-menu mnemonics from them. So only a digit accelerator is eligible, and only when no other candidate in the source uses that digit at any level (flattening removes the per-menu scope that made duplicates legal) and the slot is free. Letter accelerators are dropped and counted.

Alternative: assign slots in source order to the first nine entries. Rejected: it would invent bindings the user never chose.

### 6. Encodings decode strictly, without a new dependency

TC decoding goes in this order:

1. Whole-file UTF-16LE or UTF-8 byte-order mark.
2. Otherwise, byte-level ini parsing with per-value handling. A value with the `EF BB BF` signature is UTF-8.
3. Other non-ASCII values use the explicit `--encoding`. On any platform the choices are `utf-8`, `utf-16le` and `windows-1252` (a built-in 128-entry table). On Windows, `codepage:N` is also accepted.
4. In `auto` mode, UTF-8 is used only if the whole file is valid UTF-8. Otherwise Windows uses the system ANSI code page through the platform conversion with invalid-character failure. That needs the `Win32_Globalization` feature on the existing `windows` dependency. Other platforms get a typed encoding error.

The other formats decode as follows:

- DC XML must be UTF-8. Any other declared encoding is a typed error.
- GTK bookmarks are UTF-8 text with percent-encoded bytes. Decoded bytes keep 8b's lossless path representation.
- Helm files are UTF-8 TOML.

Replacement characters are never inserted.

Alternative: `encoding_rs` for all legacy code pages everywhere. Deferred (see Open Questions). It is a new dependency for a one-time migration path, and Windows, where TC runs, already converts any installed code page.

### 7. Variables use F6 when present, otherwise single-pass expansion

`%NAME%` references in native filesystem path text are recognised. Typed Helm template environment references use the same fixed-override and unsupported-reference fallback rules. URI text in every source, including TC/DC URI values, follows URI percent-decoding and never treats percent escapes as native variables; a raw `%NAME%` is invalid URI syntax rather than a new interpolation form.

- **If `favorite-dynamic-targets` (F6) has synced** when this is implemented, a reference that F6's grammar supports becomes an F6 dynamic target. The template is kept and the preview shows F6's resolved form, using F6's bounded resolution with no I/O at preview time.
- **Otherwise** the reference expands once, without recursion. Explicit overrides are used first (at most 32, each value at most 4 KiB), then the importing process environment. The preview shows `original → expanded`.

Anything unresolved is reported by name. TC's `%COMMANDER_PATH%` is normally unset outside TC, so the wizard and `--set-var` let the user supply it instead of Helm guessing an install directory. Expanded results must be absolute.

**Approved clarification, 2026-11-15:** Explicit import overrides become fixed literal fragments before remaining references are converted to F6 tokens. Escape braces in those fragments when a template remains, and never recursively interpret percent or brace text supplied by an override. References supplied by the ordinary environment remain dynamic where F6 supports them. If every reference was explicitly overridden, store an ordinary literal target. The preview distinguishes fixed overrides from references kept dynamic. F6 stores no override map, so a temporary preview-only override must never be mistaken for a value available after restart. This adds no settings or store format.

Alternatives:

- Always expand, even when F6 exists. Rejected: the favorite would stop following the variable.
- Reject every variable. Rejected: it would drop a large share of real TC hotlists.

### 8. Second-pane targets become F3 pairs or a noted drop

TC `pathN` and DC `Target` map to `favorite-places` (F3) pair records when F3 has synced. F3's own proposal expects this mapping, and F3 decides the store version written. Otherwise only the primary target is imported, and the dropped path appears in the candidate's notes.

DC `PathSort`/`TargetSort` are ignored with a note. Mapping them to F3 view presets needs verified sort-code fixtures and is deferred.

### 9. Remote targets match exactly one saved connection

`sftp://` and `smb://` URIs, and UNC paths imported on non-Windows platforms, are matched against the saved-connections snapshot. A match needs the same kind, host (ASCII case-insensitive), effective port (default 22 for SFTP), user and SMB share.

- Exactly one match gives a remote favorite with that connection ID and the provider-relative path.
- No match gives the remote-without-connection status. The message suggests saving the connection and re-running.
- Several matches give the ambiguous status and list the IDs.

On Windows, drive paths are local targets parsed by 8b's shared path parser. Windows UNC imports, including file URIs with a non-local authority, are explicitly unsupported because Helm has no local UNC routing. They are not silently matched to saved connections. On other platforms a drive path is unsupported with a platform reason. Import never creates connections and never stores credentials. TC `ftp://` entries are an unsupported scheme.

**Approved scope clarification, 2026-11-15:** The user's latest choice keeps full local UNC routing in a separate VFS change. This corrects the original assumption that native conversion, share routing, restored tabs, exports and operation destinations already supported UNC. This change reports the limitation with a typed unsupported reason and retains the specified non-Windows saved-connection matching branch.

Alternative: create a saved connection on the fly. Rejected: credentials and trust decisions belong to the connection workflow, not to a file import.

### 10. Explorer: shell enumeration, the user chooses, Finder deferred

The Windows probe works as follows:

1. On a dedicated COM thread, open the Quick Access shell folder by parsing name.
2. Enumerate items through documented shell item interfaces.
3. For each item, request only its file-system path, display name and folder/file-system attributes. It never requests validation, binds contents or creates context-menu handlers.
4. Stop at 500 items or 10 seconds. Cancellation abandons the thread's result.

A bind failure returns typed unavailability. The namespace ID is stable in practice but is not a documented API contract.

Every candidate notes that its pin state is unknown and starts unselected. Nothing is preselected, which keeps Explorer's own separation between user-pinned folders and automatic frequent folders.

Rejected alternatives:

- Canonical verb inspection. It loads third-party shell extensions into Helm's process.
- `System.Home.IsPinned`-style properties. They are undocumented and vary by build.
- Parsing `automaticDestinations-ms`. It is an undocumented compound file that needs a new parser dependency and reads activity history, which Decision 4 keeps apart from favorites.

Verified platforms are recorded in evidence (Windows 10 22H2 on the development machine, plus Windows 11 if one is available).

Finder sidebar import is deferred and documented as unsupported.

### 11. The Helm favorites file is a separate portable format

`crates/helm-core/favorites-export.toml.example` ships the schema:

```toml
format = "helm-favorites"
version = 1

[[group]]
name = "Work"

[[favorite]]
label = "Helm"
group = "Work"
alias = "helm"
quick_key = 1
target = { kind = "local", path = "/home/me/Projects/helm" }

[[favorite]]
label = "Server logs"
target = { kind = "remote", path = "/var/log", connection = { kind = "sftp", host = "dev.example", port = 22, user = "me", nickname = "Dev server" } }
```

- Local paths use 8b's lossless path encoding.
- F3/F6 kinds are written as their typed variants when present. Repair-needed entries are written as `kind = "unresolved"` with their reason.
- Import rejects unknown top-level fields and versions, but classifies unknown target kinds per entry for forward compatibility.
- Aliases and slots go through the store's validator in force. That includes any `favorite-alias-paths` (F4) alias grammar. Conflicting or invalid ones are dropped with a note.

Alternative: export a copy of `hotlist.toml`. Rejected: it carries store revisions and machine-local connection IDs, and restoring it would overwrite rather than merge. Copying the file remains the documented backup route.

### 12. GTK bookmarks is the one foreign export

It is cheap: one URI and label per line. It is readable by GTK file choosers and Nautilus, and it round-trips through the GTK importer.

- Remote favorites are written as `sftp://user@host:port/path` or `smb://host/share/path` from the non-secret descriptor.
- Groups, aliases, slots, pairs, dynamic targets and repair-needed entries are dropped and counted.
- The file goes only to the user's chosen path. The default suggestion is a new file in the active pane's folder, never the live `~/.config/gtk-3.0/bookmarks`.
- Overwriting an existing file needs confirmation.

TC and DC export are deferred. Writing into their live configuration files is riskier, and Double Commander can already import from TC.

### 13. Surfaces

Proposed IDs, frozen in task 1.3:

- **Commands:** `hotlist.import.preview`, `hotlist.import.apply`, `hotlist.import.cancel` and `hotlist.export`. They follow the multi-rename naming, and have no default bindings (P3).
- **Query:** `Query::FavoritesImportPreview { preview, offset, len, status }`.
- **CLI one-shot:** `helm-cli hotlist import|export`. It opens a short-lived workspace with `--store`/`--connections-store`, like `settings`. If 8b already adds a top-level `hotlist` subcommand, these become actions of it. Output records are `import-summary:`, `import-candidate:`, `import-applied:` and `export:`, each followed by JSON.
- **CLI directives:** `exec hotlist.import.preview {…}`, `query-api {"FavoritesImportPreview":…}`, `exec hotlist.import.apply {…}`, and 8b's Undo command. These are the P2 loop, and include Undo.
- **Desktop.** The wizard lives in 8b's favorites manager. It picks paths with a path field that uses 8b's bounded completion, or with "Use selected file" from the active pane. No dialog plugin is added. Default-location suggestions checked only after the user opens a source:
  - TC: `%APPDATA%\GHISLER\wincmd.ini`.
  - DC: `%APPDATA%\doublecmd\doublecmd.xml`, or `$XDG_CONFIG_HOME/doublecmd/doublecmd.xml`.
  - GTK: `$XDG_CONFIG_HOME/gtk-3.0/bookmarks`, then legacy `~/.gtk-bookmarks`.

  Checking a suggestion is one metadata call on explicit user action.
- **TUI.** The TUI gains exhaustive matches for the new variants. Imported records appear through 8b's external-change refresh in order 9's manager. Help and docs point to `helm-cli hotlist import`.

### 14. Bounds

| Item | Bound |
| --- | --- |
| Foreign source file / Helm favorites file | 8 MiB / 16 MiB (read cap + 1 byte) |
| Candidates per preview | 10,000 |
| Line or XML attribute value | 64 KiB |
| XML element depth / submenu depth | 32 / 32; DOCTYPE rejected |
| Variable overrides | 32, value ≤ 4 KiB, single pass |
| Explorer enumeration | 500 items, 10 s deadline, cancellable |
| Preview window | 50 default, 200 max |
| Pending previews per workspace | 1 |
| Skipped-command display | label + first token ≤ 80 chars |
| Import Undo record | ≤ 10,000 favorite IDs + ≤ 256 group IDs |

## Risks / Trade-offs

- [Format drift across TC/DC versions] → Fixtures captured from real TC 10/11 and DC 1.x configs. Tolerant per-entry classification. Unknown constructs are reported, never guessed.
- [Misdecoded legacy text creates wrong paths] → Signatures first, strict decoding, no replacement characters. An explicit choice is required when the encoding is ambiguous, and the preview shows decoded text before apply.
- [Hostile files (entity bombs, huge lines, deep nesting)] → Read caps before parsing, no DTD, depth and line caps, typed limit errors. Property tests and hostile fixtures.
- [Explorer enumeration stalls on offline network pins or misbehaving shell components] → Explicit action only, a worker thread, attributes and path only, no context-menu handlers, deadline and cancellation. The limitation is documented.
- [Variable expansion depends on the importing machine] → The preview shows original and expanded text. Overrides exist, F6 templates are used when available, and expansion is single-pass.
- [A large import floods the collection] → Counts per status, limit refusal before writing, and a single Undo.
- [Export reveals host names, user names and paths] → No credentials or IDs. The user chooses the destination and overwrite is confirmed. Docs state what the file contains.
- [F3/F6 not yet synced] → Documented fallbacks (a note on the dropped path; expansion), chosen at implementation reconciliation. No requirement waits on them.
- [No cross-process Undo for the one-shot CLI] → Dry run first, digest/revision binding, and printed created IDs. The session and desktop Undo cover interactive use.

## Migration Plan

1. After 8b and order 9 sync, reconcile the final store transaction, Undo, path-parsing, completion and API version contracts. Also record whether F3, F4 and F6 have synced.
2. Land the parsers and fixtures, then classification, apply and export in core, then API/registry, then CLI, desktop and TUI consumers together, with snapshot updates.
3. There is no store schema change. The new Helm favorites file starts at version 1 with a checked example. If F3 pairs are imported, F3's own v3 write and backup rules apply.
4. Rollback: Undo, or remove by the printed IDs. Older builds are unaffected because the store schema is unchanged. Unused favorites files can be ignored.

## Open Questions

- Should non-Windows users get legacy code pages beyond Windows-1252? That would add `encoding_rs` under an ADR. Decide from user reports. The spec's explicit-encoding error already covers the gap.
- Is a TC or DC export worth adding after GTK? Decide from demand.
- Should default-location suggestions read TC's `IniFileName` registry value for portable installs? This is deferrable: the path field already works.
- Revisit Finder sidebar import if macOS gains a supported API for sidebar items.

## Verification

- **Parser fixtures** under `crates/helm-core/tests/fixtures/favorites-interchange/`:
  - TC: UTF-16LE, ANSI with per-value signatures, UTF-8, deep and unbalanced menus, numbering gap, `RedirectSection`, commands, `pathN`, variables, accelerators.
  - DC: with and without `Target`/sort attributes.
  - GTK: local, remote, virtual, percent-encoded, unlabeled.
  - Helm files: v1 and unknown kind.
  - Hostile: entity declaration, over-cap file, long line, depth 33.
  - Property tests: parsers never panic and stay within bounds.
- **Core tests.**
  - Classification: already saved, source duplicate, shared label, remote matching, limit excess.
  - Apply: conflict, I/O failure all-or-nothing, append order, group joining, single Undo, Undo conflict.
  - Export: exact round trip, no IDs or secrets, overwrite and store-path refusal.
  - Zero provider, metadata or connection calls during preview and apply.
- **CLI loops.**
  - A dry run leaves the store bytes unchanged.
  - Digest and revision binding.
  - A directive session covering preview, page, apply, query, Undo and query, asserting domain state.
  - Export, then import into a fresh store.
- **Desktop.** Native acceptance of the wizard, covering TC import with a deselection, then Undo, then export. Windows Explorer via the fake probe in tests. The real enumeration is checked manually on recorded Windows builds.
- **Measurement (not gates).** Preview of a 10,000-entry TC fixture and apply, on recorded reference hardware, with 500 ms and 1 s targets.
