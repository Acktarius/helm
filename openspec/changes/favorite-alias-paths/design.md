## Context

See proposal.md for the motivation. This section separates what exists today from what 8b adds.

**Today (September 29, 2026).** No text entry anywhere classifies user paths through a shared parser.
- The desktop path bar is a breadcrumb `<nav class="panel__breadcrumbs">` in `panel/FilePanel.tsx`. Its buttons carry typed `data-target` values, and it has no editable address field.
- `hotlist.toml` v1 stores `name`/`path` pairs and has no aliases (`crates/helm-core/hotlist.toml.example`).
- `find.start` parses its optional `root` with `VPath::parse`, which requires a leading `/` (`workspace/find.rs::start_find`). So `@x` is rejected today.
- `helm-cli` path arguments are clap `PathBuf`s (`apps/helm-cli/src/lib.rs` `Commands`). `ls` maps them with `VPath::from_os_path`, and a relative `@x` currently means `./@x`. clap is used with the `derive` and `env` features only, so there is no `@argfile` expansion.
- `helm-cli` locates the store through `--hotlist-store` or `data_dir()` (`hotlist_store_from_flag`) and ignores `HELM_HOTLIST_FILE`. The desktop and TUI each honor that variable (`apps/helm-desktop/src/hotlist_file.rs`, `apps/helm-tui/src/hotlist_file.rs`).
- The workspace stdin `navigate` directive takes a typed JSON `VPathRepr`.

**Text entry and AltGr.** On Windows, AltGr arrives as Ctrl+Alt, so a Slovenian `@` (AltGr+V) is a problem in both frontends:
- The desktop builds `Ctrl+Alt+@` in `keys/chord.ts::chordFromEvent`.
- The TUI's palette input ignores any key whose modifiers are not NONE or SHIFT (`apps/helm-tui/src/app.rs::handle_palette_key`). If the order-9 picker copies that filter, `@` cannot be typed on those layouts.

**After 8b (planned, not implemented).**
- Favorites have stable IDs and optional unique aliases: at most 64 bytes, compared through a documented Unicode lowercase key, with no character-class rule.
- Core owns a cached favorites snapshot that is refreshed on external change and never reread per search.
- The Favorites & folders picker combines search with explicit path entry. The shared parser recognizes absolute, `~/`, `./`, `../`, Windows drive/UNC and supported remote addresses.
- Local folder completion is asynchronous and bounded.
- Pick-only resolution (8b task 5.6) returns typed destinations without side effects. Store revisions and query generations are exposed.

**Other dependencies.** Order 9 adds the terminal picker. `copy-move-dialog` adds the editable F5/F6 destination field, and its interpretation rule decides between a destination directory and a rename. F1 (`favorites-as-destinations`) adds plain-text favorite suggestions to that field and states that `@alias` belongs to F4.

## Current-source amendment — 2026-11-01 (task 1.2)

The September context above is historical. The prerequisite reconciliation and
implementation-ready contract freeze are in
[`evidence/favorite-alias-paths/README.md`](../../../design/workspace-refresh/evidence/favorite-alias-paths/README.md#contract-freeze--task-12-2026-11-01).
Use that freeze for the exact additive fields and production seams; the decisions
below retain the original rationale with these current-source corrections:

- 8b, order 9, F1 and F3 are shipped. The shared parser and both pick-only APIs
  exist; extend them. Pairs refuse alias resolution as not one folder, while
  ordinary folder aliases ignore view presets. The TUI transfer field already
  exists and consumes the same contracts as desktop.
- Final 8b validation still uses the generic name rule, so decision 10's tolerant
  legacy load is required. Enforce addressable tokens on new/changed aliases;
  retain unchanged legacy tokens during unrelated writes and flag their usability.
- One pure OS-string lexical resolver serves cached workspace and immutable CLI
  snapshots. Rebuild its index at `FavoriteState::index_snapshot`, never by reading
  during typing. Keep native rest data lossless and ordinary input unchanged.
- Read-only CLI resolution accepts shipped v2 and v3, refuses versionless/v1,
  and caches at most one lazy read result per process. Workspace's ordinary store
  attachment retains its existing lifecycle independently of alias expansion.
- Retain frontend API v2 / `helm-api` 0.2.0 with an explicit F4 feature compatibility
  narrative, optional/defaulted additions and matching updated consumers. This
  supersedes Migration Plan step 2's proposed API version bump; no new version
  mechanism or persisted schema version is introduced.
- Folder-open, Find (legacy and multiple custom roots), and transfer confirmation
  carry the displayed typed target, raw entry and store revision through commit.
  Recheck before side effects; changed outcomes show a stale result and require a
  new deliberate commit. Existing generations and captured-source fences remain.

The freeze introduces no new command IDs, global bindings, dependency, target kind
or store schema. Alias names complete at 20 default / 50 maximum; child completion
continues only through the existing local picker seam. Frontends submit raw text
and render core classification without alias parsing.

## Goals / Non-Goals

**Goals:**
- One core grammar and resolver for `@alias[/rest]`, used by every folder-entry surface.
- Zero I/O while typing.
- Exact and predictable resolution with typed failures.
- Display before commit, with a revision check at commit.
- No change to how text without a leading `@` is handled.

**Non-Goals:** the proposal's non-goals, plus the following. No store schema version change. No new command IDs or key bindings. No new crate or npm dependency. No frontend-side alias logic.

## Decisions

### 1. `@` sigil, special only as the first character

An alias path is recognized only when `@` is the first character of the entry text, after whatever leading-whitespace handling 8b's parser applies to its other explicit forms. Nowhere else does `@` mean anything: `work @logs` is a search, `/data/@eaDir` is a path, and `@a/@b` has a literal `@b` segment.

**Why `@`:** it is not a path root on any platform, and POSIX shells do not expand it. Names that begin with `@` are uncommon but real (`node_modules/@types`, Synology `@eaDir`/`@Recycle`), which is why decision 2 exists.

**Alternatives considered:**
- Directory Opus's `/alias`: collides with POSIX absolute paths.
- `~name`: POSIX `~user`.
- `$name` or `%name%`: environment variables, whose native forms F6 accepts.
- `:name`: drive letters and URL schemes.
- `{name}`: F6 templates.

### 2. Escape through forms that already exist

A literal name that begins with `@` is written as `./@name`, `.\@name` on Windows, or any absolute path. Every unknown-alias error carries this hint. It is computed from the text alone, never by probing the disk.

**Alternatives considered:** doubling (`@@name`) or a backslash escape. Both were rejected. `\` is the Windows separator, and doubling is a second rule to learn that the existing relative forms already cover.

### 3. Exact alias match only, with the same key as uniqueness

Resolution looks up the alias through the same Unicode lowercase comparison function the store uses to enforce uniqueness. Uniqueness and resolution therefore cannot disagree, and exact resolution can never be ambiguous. 8b rejects stores with duplicate aliases, and `project-places` (F8) keeps `@alias` a personal-favorite feature. The alias namespace is the user's favorites store only.

Labels, groups, paths, recents and tabs never resolve through `@`. Labels repeat, so resolving by label would bring ambiguity back.

**Alternatives considered:**
- Unique-prefix resolution: rejected. `@lo` would silently change meaning when `local` is added, which breaks scripts.
- Falling back to a relative path when the alias is unknown: rejected. The meaning would depend on disk state and store contents.

A name that matches only labels returns unknown-alias. That error lists up to 5 candidates (prefix aliases in saved order, then favorites whose label equals the name, each with its ID) and never chooses one.

### 4. Grammar and lexical join

```text
alias-path = "@" alias [ sep rest ]
alias      = 1..64 UTF-8 bytes, ends at the first sep or end of text
sep        = "/"   (all platforms)   |  "\"  (Windows only)
rest       = segments split on sep; "" and "." dropped; ".." pops only above the alias base
```

- **Trailing separator.** A trailing separator sets `directory_intent`, which the transfer interpretation rule uses.
- **Literal rest.** Rest segments are literal: case is preserved, and there is no glob, `~`, environment-variable or `{…}` expansion. On Unix, CLI arguments keep exact OS bytes in the rest through the lossless `VfsName` segments. The alias itself must be UTF-8.
- **Joining.** The join is lexical on the favorite's typed target:
  - local: `VPath` segments;
  - remote: provider-relative path under the saved-connection reference.
- **No resolution tricks.** There is no canonicalization and no symlink resolution.
- **`\` outside Windows.** On non-Windows platforms a `\` inside the alias part is an invalid-alias-path error ("not a separator here"), because the token rule forbids `\` in aliases.

**Alternative considered:** letting `..` climb above the alias base. Rejected. For a remote favorite the result could leave the saved folder in ways the reference cannot express, and the display would hide the real target. Users who want the parent can type it.

### 5. One pure resolver, fed by two snapshots

Core exposes one pure function: text plus snapshot gives a classification, then a resolution through pick-only.

- **Workspace surfaces.** These use 8b's cached favorites snapshot, extended with an alias index: a map from normalized key to favorite ID, plus keys sorted for prefix completion. The index is rebuilt whenever the cache refreshes. At most 10,000 records makes the rebuild O(n log n). Lookup is O(log n) or better, and completion is O(log n + k).
- **`helm-cli` one-shots.** These build the same snapshot from a single read-only load (decision 11).

8b's pick-only resolution is the only path to a destination, so remote references, repair states and F6 dynamic kinds behave exactly as they do for picked favorites. Regression counters assert that resolving and completing make zero provider calls, zero store-file reads and zero network requests.

**Alternatives considered:**
- Parsing in each frontend: rejected under P1/P2 because the rules would be duplicated and would drift.
- Rereading the store on every keystroke: rejected because it means I/O while typing.

### 6. Typed outcomes, no silent fallback

| Outcome | Carries |
| --- | --- |
| unknown alias | entered name, at most 5 suggestions with IDs, `./@name` hint |
| alias unavailable | cause: no store, load failure, no valid revision, or a store the CLI has not migrated |
| invalid alias path | reason: empty, longer than 64 bytes, forbidden character, escapes target, unsupported separator |
| target needs repair | favorite ID and 8b's repair cause |
| not a folder destination | favorite ID; for example an F3 pair has two targets |
| stale resolution | expected and current revision, plus the new resolution or error |
| local-only (CLI one-shots) / not connected (Find, F5/F6) | alias and the connection name |

Every failure keeps the entered text and navigates nothing.

### 7. Display before commit, recheck at commit

Every alias result carries the store revision it was resolved at. At commit (picker Enter, transfer confirm, `find.start`), core re-resolves against the current snapshot:

- identical destination: proceed, even if the revision changed;
- different destination or an error: refuse with a stale-resolution result and display the new outcome.

This matches 8b's rule that an established selection cannot redirect Enter, `copy-move-dialog`'s "the job carries the destination shown", and F6's rule that a mismatched preview does not navigate.

**Alternative considered:** resolving only at commit and skipping the preview. Rejected, because the user would confirm a destination they had not seen.

### 8. Completion

After `@` with no separator, core completes alias names from the index:

- **Order.** Exact match first, then prefix matches in saved favorite order.
- **Bounds.** 20 completions by default and 50 at most, with a more flag. A request above 50 returns a typed invalid-limit error.
- **Contents.** Each completion carries the stored spelling, label, ID and display destination. Tab inserts `@<stored-alias>/`.

After a separator, the picker (desktop and TUI) reuses 8b's asynchronous local-parent completion on the resolved local parent. It rewrites the offered text back to `@alias/…` form and inherits 8b's generations and cancellation. Remote targets get no live child completion, because 8b deferred it.

The F5/F6 field offers alias-name completion only, because F1 excludes child-folder completion there. In that field, `@` text replaces F1's plain-text favorite suggestions. It does not add to them.

### 9. Accepting surfaces are folder-entry fields only

**Accepted:**
- the 8b picker, from every entrance: Ctrl+D, the toolbar, the path-bar star, Go to folder;
- the F5/F6 destination field;
- `find.start` root text: desktop "Search in", the TUI form, CLI `find --root`;
- the order-9 terminal picker;
- `helm-cli` content path arguments;
- 8b's text-path workspace command arguments.

**Not accepted**, as listed in the folder-navigation spec. Resolved values leave the parser as typed destinations, and `@alias` text is never persisted into a session, queue, favorite target or history.

**No new path bar.** There is no editable path bar today, and the picker is the path entry. A future editable path bar must call the same parser and would inherit the grammar.

**Find root is included.** The organizing principle ("usable wherever a path is accepted") applies here, and CLI `find --root` would otherwise differ from desktop Find. The change is one branch before `VPath::parse`: `@x` is rejected there today, so nothing changes for existing input.

**The favorite editor's target field refuses alias forms.** Accepting them would either chain aliases or quietly snapshot a path the user may think is a reference.

### 10. Addressable alias token rule, with tolerant load

New and edited aliases must satisfy all of the following:
- 1 to 64 UTF-8 bytes;
- no `/` or `\`;
- no Unicode whitespace or control characters (standard-library character classes);
- no leading `@`;
- not `.` or `..`.

Aliases stored earlier under 8b's looser rule still load, stay unique and searchable, and are flagged in observations as not usable with `@`. The manager shows Edit for them. There is no schema version change and no load failure, which would otherwise become a store outage for users who already have such aliases.

If 8b's final validation already includes this rule, task 1.2 records that and the tolerant-load path is dropped.

**Alternative considered:** rejecting such stores at load. Rejected as a regression that looks like data loss.

### 11. CLI: resolve lazily, read-only, same store policy

- **Which arguments.** Only arguments whose first character (as an OS string) is `@` trigger resolution.
- **Locating the store.** `--hotlist-store` where present, otherwise `HELM_HOTLIST_FILE`, otherwise `data_dir()/hotlist.toml`. This matches the desktop and TUI. `workspace` honors the variable too, which is a small documented change.
- **Reading it.** One read of at most 16 MiB (8b's file bound), with 8b's v2 validation and no transaction lock, migration or write. A v1 or versionless file returns alias-unavailable ("open Helm or `helm-cli workspace` once to migrate").
- **Local aliases** become the resolved OS path, and the rest of the command runs unchanged. Tests assert that `ls @proj/src` and `ls <resolved>` produce identical output.
- **Remote aliases** return a typed local-only error that points to `helm-cli workspace`, where 8b's folder open handles connections.
- **Documentation.** Docs record the BREAKING change for `@`-leading relative arguments. They also record that PowerShell treats a bare `@name` argument as splatting, which can drop the argument silently, so it must be quoted as `'@logs'`. Finally, they state that `helm-cli` never supports `@argfile` response files.

**Alternative considered:** a new `--alias` flag. Rejected because the aim is the same syntax everywhere.

### 12. Transfer destination field (needs F1)

The field sends its text to the shared parser. A bare alias, with or without a trailing separator, is always a destination directory, even if that folder is now missing. In that case the transfer fails through the ordinary missing-destination path and never renames a single item to the favorite's path.

`@alias/rest` then follows `copy-move-dialog`'s interpretation rule on the resolved path, and the dialog shows both the resolved path and the interpretation. A remote alias follows F1's availability rule: usable only while connected, never connecting from the dialog. Confirmation uses decision 7.

### 13. Text entry must accept AltGr and IME characters

A character produced by composition or AltGr is text in these fields, even when the platform reports Ctrl+Alt:
- **Desktop:** the field's input path wins over chord resolution.
- **TUI:** a `Char` key event with Ctrl+Alt is inserted in these fields instead of being dropped.

Native checks cover Slovenian and German layouts on Windows. The Linux WebKitGTK Playwright harness cannot reproduce Windows AltGr, so the Windows check uses the existing WebView2 driving route, is recorded as evidence and states its platform limits.

### 14. Sibling contracts, by reference only

- **F1:** plain-text suggestions stay F1's, and `@` text switches the field to alias mode.
- **F2:** per-favorite bindings use stable IDs, not aliases.
- **F3:** a pair favorite yields not-a-folder-destination. Its per-entry view presets do not apply, because alias navigation is explicit-path navigation and F3 applies presets only on favorite activation.
- **F6:** a dynamic favorite resolves by F6's pick-only rules first, and then the rest is appended. `{…}` templates and `@` stay disjoint. For targets that F6 resolves with I/O only on explicit intent, the display shows F6's unresolved form until commit or Show target, so F4 adds no I/O.
- **F7:** an alias resolves the favorite's recorded target, and relocation happens only through F7's confirmation.
- **F8:** project places contribute no aliases.
- **F9:** imported aliases must pass decision 10's rule.

## Risks / Trade-offs

- [Existing CLI scripts pass relative `@name` arguments] → BREAKING note, the `./@name` hint in every unknown-alias error, and docs. Only CLI arguments are affected, because 8b's picker has not shipped yet.
- [PowerShell splatting can remove an unquoted `@name`, so `ls` silently lists `.`] → Docs and examples quote it as `'@logs'`, and running-helm has a callout. This cannot be detected from inside the process.
- [AltGr `@` is swallowed as a Ctrl+Alt chord, or dropped by TUI modifier filters] → Decision 13, plus native layout tests and a TUI regression test on Ctrl+Alt `Char` events.
- [A favorite is re-pointed between display and commit] → Revision recheck at commit (decision 7).
- [Users expect `@lo` to work like completion] → Completion while typing, plus unknown-alias suggestions. Commit stays exact.
- [Legacy aliases that are not addressable confuse users] → Observations flag them and the manager offers Edit. Search still finds them.
- [On Windows, a remote folder name that contains `\` cannot be reached through `@server/a\b`] → Documented limit. That folder is still reachable by navigating the listing.
- [`@file` means a response file in rustc/MSVC/javac] → `helm-cli` documents that it never expands argfiles.
- [An index rebuild with 10,000 favorites on external change] → The work is bounded by 8b's count limit, happens only at refresh time, and is measured in task 8.2.

## Migration Plan

1. Land after 8b and order 9 sync. Reconcile the final parser entry point, pick-only shapes, comparison key, cache refresh hook and API versioning mechanism (task group 1).
2. Ship the core grammar, index, completion, token rule and `find.start` root together with the API version bump, snapshots, generated types, and CLI and TUI consumers. The store schema is unchanged, so older builds keep reading every store this change writes.
3. Wire the desktop picker and Find. Wire the transfer field after F1 syncs.
4. Rollback: older binaries read every store this change writes and lose only `@` entry. The CLI goes back to treating `@x` as a relative path, and the rollback notes say so.

## Open Questions

- Should the manager's "Add path" field later resolve `@alias/sub` into a concrete, non-referencing target instead of refusing it? The grammar would not change, only one field's acceptance.
- Should the TUI gain a transfer destination field? None is planned; if one is added, it inherits the parser automatically.

## Verification

**Core.**
- A golden corpus of 8b parser inputs shows classification unchanged for all text that does not begin with `@`.
- Grammar tests cover:
  - Unicode and case-variant aliases, and 64 versus 65 bytes;
  - `@`, `@/x`, trailing separators;
  - `..` inside the base and above it;
  - Windows `\` and non-Windows `\`;
  - non-UTF-8 rest bytes on Unix.
- Remote, repair-needed, not-a-folder and dynamic-kind resolution return typed results.
- Counters show zero provider, store-file and network calls for 1,000 aliased favorites.
- Tests cover completion order, limits and the invalid-limit error, and a stale revision at commit.

**Store.** The token rule and a tolerant legacy load.

**CLI.**
- `ls`/`find --root`/`copy` with aliases match the resolved-path runs.
- `./@types` is taken literally.
- A malformed store file is never read for plain arguments.
- Remote alias gets the local-only error.
- A v1 store gets alias-unavailable.
- The workspace pick-only loop leaves panes and connection attempts unchanged, and folder open reaches the exact fixture folder.

**Desktop.** Native Linux acceptance of the picker modes, the escape, errors, stale resolution and Find root. A Windows AltGr check.

**Transfer.** The dialog shows bare-alias directory intent and sub-path rename, refuses a disconnected remote, and submits exactly one job carrying the displayed destination after a re-point.

**TUI.** TestBackend snapshots and pseudo-terminal acceptance, including a Ctrl+Alt `@` event.

**Latency.** Alias completion and resolution stay within 8b's proposed 50 ms warm p95 search update with 1,000 aliased favorites on recorded reference hardware, measured separately from regression tests.
