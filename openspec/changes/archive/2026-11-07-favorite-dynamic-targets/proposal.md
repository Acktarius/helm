## Why

After 8b a favorite names one fixed folder. Folders that move with the date (`Reports/2026/09`), differ per machine (`C:\Users\irena\Documents` against `/home/irena/Documents`) or depend on where you are (the repository you are working in, the newest build folder) still need manual navigation, and a `hotlist.toml` copied to another machine points at paths that do not exist there. Resolving these targets when the favorite is opened keeps warm search free of I/O and makes one store portable across machines.

## What Changes

- Add roadmap item **F6** `favorite-dynamic-targets`. It starts after `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (order 9) complete and sync. Where `favorite-alias-paths` (F4) has landed, its `@alias` path grammar and this change's `{…}` template grammar stay disjoint; neither change waits for the other.
- Add a **dynamic target** variant for favorites: an explicit template kind, never inferred from braces in an ordinary path (real folder names contain `{GUID}`, `%` and `$`). One `{…}` grammar with a closed token set:
  - date tokens `{yyyy}`, `{mm}`, `{dd}`, `{yyyy-mm}`, `{yyyy-mm-dd}` from the local calendar date of the machine running Helm, taken once per resolution;
  - known-folder tokens `{home}`, `{desktop}`, `{documents}`, `{downloads}` and environment variables `{env:NAME}`; the editor and `helm-cli` accept native input forms (`%NAME%` on Windows, `$NAME` / `${NAME}` on POSIX) and save them as `{env:NAME}`, so the same file parses the same way on every OS;
  - `{newest:PATTERN}`: the newest child folder of the resolved parent whose name matches a `*`/`?` pattern, found with one bounded listing and no recursion;
  - `{repo}`: the nearest ancestor of the current folder (or that folder itself) containing a `.git` entry, found with a bounded ancestor walk on local folders only.
  - Unknown or misplaced tokens are typed validation errors when the favorite is saved or the store loads.
- Resolve dynamic targets **only when a favorite is opened or explicitly previewed**. Opening the picker, searching and paging never resolve. Date, known-folder and environment tokens resolve without any directory listing, metadata or network I/O. `{newest:…}` and `{repo}` do bounded local I/O only on explicit intent, stay cancellable, and never hold the workspace lock.
- Show the resolved path before navigating: the picker detail shows the resolved path of the highlighted dynamic favorite. `{newest:…}` and `{repo}` targets show it after an explicit Show target. If a displayed preview no longer matches the target resolved on open, Helm reports the change and does not navigate. Failures are typed: undefined or empty variable, unavailable known folder, invalid resolved path, missing folder, no matching child, no repository, too many entries, unsupported location, and a cancelled resolution.
- Offer to **create a missing templated folder** only after explicit confirmation through the normal New folder path (the ordinary `Mkdir` operation, queue and Undo). Only segments that come from literal text or date tokens can be created, at most 8 of them. A known folder, an environment base or a `{repo}` base is never created.
- Integrate with 8b's **pick-only resolution** (the seam F1 destinations use) and with remote favorites. Date-only templates on a saved connection resolve without connecting. Known folders, environment variables, `{newest:…}` and `{repo}` are local only and are rejected on remote targets when saved.
- Store dynamic targets in the next `hotlist.toml` schema version with documented limits. A file declares that version only while it holds a dynamic target, and the first such write keeps a recoverable backup. Older builds report an unsupported version instead of misreading the file.
- Add the explicit resolve query, the create-missing-folder command, activation arguments that carry the expected resolved target, `helm-cli` product loops, desktop picker and manager support, the order-9 TUI consumer, docs, the config example and API snapshots.

## Capabilities

### New Capabilities

- `dynamic-folder-targets`: the template grammar and token set, local-date semantics, known folders and environment lookup, newest-child and repository-root resolution, resolution classes and when I/O may happen, bounds, typed errors, preview and activation consistency, missing-folder creation, and pick-only and remote scope.

### Modified Capabilities

- `hotlist-store`: dynamic target variants, field and count bounds, a gated schema version written only when needed, a backup on first raise, and validation when the store loads or is saved.
- `frontend-api`: the resolve query for saved and draft targets, typed resolution outcomes and errors, the expected-target activation argument, the create-missing-folder confirmation result and versioned snapshots.
- `command-registry`: the create-missing-folder command with confirmation, extended favorite add, edit and go schemas, availability and discoverability, with no new global bindings.
- `desktop-overlays`: dynamic rows, the resolved-path detail and Show target in the picker, typed error recovery, create-missing-folder confirmation, and the dynamic target type in the favorites manager.
- `helm-tui`: the terminal picker and manager show templates, resolved paths, typed errors and create-missing confirmation through the shared contracts.

## Impact

- **Code:** `helm-core` (template parser and validator, resolution service and context snapshot, newest-child reducer over one listing stream, repository-root walk, missing-folder plan and sequenced `Mkdir` submission, store codec and version gate, `hotlist.go` and the resolve query), `helm-platform` (a new known-folders module and a local-calendar-date function behind injectable seams), `helm-api` (query, command and outcome types, schema snapshots), `apps/helm-cli` (grammar, output, dev-fixture date and environment injection), `apps/helm-desktop` (gateway, Favorites picker and manager, New folder prompt variant, generated TypeScript) and `apps/helm-tui` (the order-9 picker and manager).
- **Docs and config:** `docs/user-guide.md`, `docs/running-helm.md`, `docs/tc-migration.md` (Total Commander `%VAR%` hotlist paths map to `{env:NAME}`), `crates/helm-core/hotlist.toml.example` (dynamic examples and bounds), Keyboard Help and command catalog text, and `design/workspace-refresh/FAVORITES.md` roadmap status at archive.
- **Dependencies:** 8b and order 9, both complete and synced. This change reuses 8b's typed targets, store transaction and revisions, folder query, pick-only resolution, activation modes and connection coordinator. It reuses the shared name glob matcher (`name_filter`) and the listing-deadline policy. **No new crate:** known folders use the `windows` 0.61 `Win32_UI_Shell` feature that is already enabled, and XDG/`$HOME` conventions (the same policy as `helm-platform::paths`, which avoids `dirs`). The local date uses existing `libc` on Unix and a `windows` feature flag on Windows, or the local-zone seam from `workspace-find-redesign` if that change already provides one (see docs/tech-stack.md).
- **Siblings:** `favorites-as-destinations` (F1) fills the destination field with the resolved concrete path from this contract. `favorite-alias-paths` (F4) appends its sub-path after this resolution. `favorites-quick-access` (F2) per-favorite bindings open dynamic favorites through the same activation. `favorite-places` (F3) owns "cursor on newest file"; `{newest:…}` here selects a folder. The store version number is coordinated with `favorite-places`.
- **Planning product e2e:** `notApplicable`, because these are planning artifacts only. Implementation is pending.

## Non-goals

- Relative date offsets (yesterday, last month), ISO week tokens, time-of-day tokens and custom date formats.
- Resolving the newest child or repository root on remote connections, or creating missing folders on remote connections.
- Recursive or multi-level newest-child search, content or size criteria, or choosing a file rather than a folder.
- Nested templates, favorites that reference other favorites, `@alias` expansion inside templates, shell expansion, and command execution of any kind.
- Automatically converting saved literal paths into templates, and background re-resolution or health probing of dynamic favorites.

## Decision record

This change is recorded as ADR-0132 (docs/adr/0132-dynamic-favorites-are-explicit-templates.md), ADR-0133 (docs/adr/0133-dynamic-targets-resolve-only-on-open-or-preview.md) and ADR-0134 (docs/adr/0134-dynamic-favorites-raise-the-store-to-v4.md).
