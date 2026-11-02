## Why

8b lets a favorite carry a unique alias, but the alias only helps search inside the picker. A user who remembers `logs` still cannot type `@logs/2026` into the F5/F6 destination, the Find root or `helm-cli`, which is what the September 29 principle asks for: a saved place should be usable wherever a path is accepted. One shared grammar keeps the frontends consistent and ensures ordinary text is never reinterpreted.

## What Changes

- Add roadmap item **F4** `favorite-alias-paths`. Implementation starts after `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (order 9) complete and sync. The F5/F6 destination-field section also waits for `favorites-as-destinations` (F1), and transitively `copy-move-dialog`, to complete and sync.
- Extend 8b's shared explicit-path parser with **alias paths**: `@alias` and `@alias/rest/of/path`. Only a leading `@` is special. The alias ends at the first separator (`/` everywhere, and `\` too on Windows). It matches a favorite **alias** exactly under the store's Unicode lowercase comparison key, never a label, a prefix or a path. The rest is joined lexically below the favorite's folder and cannot climb above it. Nothing is ever expanded or executed.
- Resolve alias paths **only through 8b's pick-only resolution**. Resolution reads the in-memory favorites cache. It does no directory listing, metadata, store-file or network I/O. A remote alias returns its durable saved-connection reference plus the joined sub-path without connecting.
- Add typed outcomes: unknown alias (with at most 5 suggestions and a `./@name` hint), favorites unavailable, invalid alias path, target needs repair, not a single-folder destination, and stale resolution at commit. No outcome falls back to a relative path, a label or a prefix.
- Add **alias-name completion after `@`**: at most 20 suggestions by default and 50 at most, taken from the cache. Where a surface already offers 8b's local folder completion, completion continues below `@alias/` for local targets.
- Show the resolved destination **before commit** on every surface. Commit uses the resolution that was displayed. If the alias now resolves elsewhere, commit is refused and the new resolution is shown.
- Accepting surfaces: the 8b Favorites & folders picker, whether opened from Ctrl+D, the toolbar, a pane's path-bar star or Go to folder; the F5/F6 transfer destination field (a bare alias is always a destination directory); the `find.start` root (desktop "Search in", TUI and CLI); the order-9 TUI picker; `helm-cli` file and folder path arguments; and the text-path arguments of shared workspace commands. `@` stays literal everywhere else: listing names, rename and new-name fields, filters and searches, the favorite editor's target field, config and store paths, and typed wire paths.
- Store: new or edited aliases must be addressable tokens (no separators, whitespace, control characters or leading `@`, and not `.` or `..`). Aliases saved under 8b's looser rule still load and stay searchable. They are reported as not usable with `@` until edited.
- **BREAKING (helm-cli only):** a CLI path argument that begins with `@` now names an alias instead of a relative path; use `./@name` for a literal name. Arguments that do not begin with `@` are unchanged, and the favorites store is read only when some argument begins with `@`.
- `helm-cli` locates the favorites store the same way the desktop and TUI do: `--hotlist-store`, then `HELM_HOTLIST_FILE`, then `data_dir()/hotlist.toml`. Today the CLI ignores `HELM_HOTLIST_FILE`, so `helm-cli workspace` run without `--hotlist-store` now honors that variable when it is set.

## Capabilities

### New Capabilities

None. Alias paths are one more explicit-path form of 8b's shared parser.

### Modified Capabilities

- `folder-navigation` (introduced by 8b): the alias-path grammar, pick-only resolution with no I/O, typed errors, cache-only completion, display before commit with a stale check at commit, and the lists of surfaces that accept `@` and surfaces that treat it literally.
- `hotlist-store`: the addressable alias token rule for new and edited aliases, and a tolerant load that flags legacy aliases which cannot be used with `@`.
- `frontend-api`: typed alias results, completion windows and errors inside 8b's folder query and pick-only shapes; versioned snapshots and generated types.
- `desktop-overlays`: alias mode in the Favorites & folders picker, the resolved-destination display, completion, errors, `@` entry through AltGr or an IME, and native acceptance.
- `transfer-request` (introduced by `copy-move-dialog`): the destination field accepts alias paths. A bare alias is always a directory, the resolved destination is shown with the interpretation, and a stale resolution is refused at confirm.
- `find-files`: `find.start` root text accepts alias paths through the shared parser, without connecting.
- `helm-cli-ls`: path arguments accept alias paths through a read-only store snapshot. Remote aliases get a typed local-only error, and store, config and fixture flags are excluded.
- `helm-tui`: the terminal picker and find root accept alias paths through core, and text fields accept printable characters typed with AltGr.

## Impact

- **Rust:** `helm-core`: the parser branch, an alias index in the favorites cache, pick-only integration, the completion source, alias token validation, and the `find.start` root. `helm-api`: typed results, errors and completion shapes, the schema snapshot, and the version narrative from 8b's mechanism. `apps/helm-cli`: resolution of leading-`@` arguments and error output. No new crate; character classes come from the Rust standard library.
- **Desktop:** the 8b picker (`HotlistOverlay.tsx`/`hotlist.ts` successor), the transfer request overlay from `copy-move-dialog`/F1, the Find overlay's "Search in" field, and generated TypeScript. Frontends only render the classification from core; they never parse `@` themselves.
- **TUI:** the order-9 picker and search form, and text entry that accepts AltGr characters (today the palette drops any key with Ctrl or Alt).
- **Docs and config:** `docs/user-guide.md`, `docs/running-helm.md` (CLI aliases, PowerShell quoting, the `./@name` escape), `docs/tc-migration.md`, and alias comments in `crates/helm-core/hotlist.toml.example`. API and insta snapshots. The store schema version and settings are unchanged.
- **Dependencies:** 8b and order 9 complete and synced. F1 (and transitively `copy-move-dialog`) for the destination-field group only. `favorite-dynamic-targets` (F6) keeps its `{…}` templates disjoint from this grammar: an alias to a dynamic favorite resolves by F6's rules and then appends the sub-path.
- Planning product e2e: `notApplicable`, because these are planning artifacts only. Implementation is pending.

## Non-goals

- An editable breadcrumb or address field in the pane path bar. The path-bar star opens the picker, and the picker is the path entry.
- Alias chains: an alias inside a favorite's target field, or aliases defined by project places, imports or templates.
- Prefix or fuzzy alias resolution on submit, falling back from an unknown alias to a relative path, and `@` anywhere but the first character.
- Live remote child completion (deferred by 8b), and child-folder completion in the F5/F6 field (F1 excludes it).
- Response or argument files (`@file`) in `helm-cli`.
- Shell, environment-variable, template or glob expansion in alias paths, and any form of command execution.

## Decision record

This change is recorded as [ADR-0128](../../../../docs/adr/0128-alias-text-resolves-to-guarded-typed-destinations-in-core.md): alias text resolves to guarded typed destinations in core, including the shared entry grammar and CLI compatibility boundary.
