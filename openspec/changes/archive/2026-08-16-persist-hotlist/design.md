## Context

`Workspace` owns an insertion-ordered `Hotlist`, but every construction path initializes it empty and `hotlist.add` mutates only memory. The desktop already exposes a complete picker, while `Query::Hotlist` and the command registry provide the shared core contract. Persistence must remain in core for P2, and it must not be mixed into `session.toml`: favorites are stable user data, while the session store is transient pane and tab state with a separate flush/debounce lifecycle.

The repository already has versioned TOML stores, platform data-directory resolution, shell path overrides, typed API errors, and atomic temp-file replacement. This change follows those patterns without a new dependency.

## Goals / Non-Goals

**Goals:**

- Preserve ordered named hotlist entries across clean and unclean process exits.
- Make an add durable before reporting success, with no in-memory mutation on write failure.
- Load the same core-owned store in desktop, CLI, and TUI workspaces.
- Surface invalid or unreadable stores instead of silently presenting a fresh empty list.
- Prove the result through two CLI processes and a real desktop/WebKit restart.

**Non-Goals:**

- Hotlist delete, rename, custom labels, sync, import/export, or frecency.
- A TUI hotlist picker; the TUI only attaches and diagnoses the shared store here.
- Live cross-process change watching or multi-writer locking.
- Migrating transient pane/session state into the hotlist file.

## Decisions

### Use a separate core-owned versioned TOML store

Add `HotlistStore` in `helm-core`, defaulting to `data_dir()/hotlist.toml` with an injectable full path. Its v1 schema is an ordered `[[entry]]` list containing `name` and VPath string `path`. Missing files load empty; a missing version reads as v1; unsupported versions, duplicate names, malformed fields, and invalid paths fail with typed errors. Ship a checked example beside the crate.

This is preferred to `session.toml` because clearing or replacing a workspace session must not erase favorites, and preferred to `settings.toml` because a user-managed ordered collection is not a preference field. Frontend storage is rejected because it would split the headless and desktop products.

### Save immediately and atomically

`hotlist.add` performs a store read-modify-write: load the latest disk entries, overwrite or append the name in place, write a sibling temporary file, rename it over the target, then replace the workspace's live hotlist with the returned saved value. A failed load or save returns a typed error and leaves the live and prior on-disk values unchanged. Reloading before upsert avoids an already-running workspace erasing an entry written later by another process; truly simultaneous writers retain the repository's existing single-writer assumption.

When no store is attached, the product command refuses with a typed no-store I/O error rather than claiming a durable add. The raw `Hotlist` collection remains usable in focused unit tests, but shipping shells attach a store before dispatch becomes available.

### Attach once at interactive shell startup

Desktop and TUI resolve `HELM_HOTLIST_FILE`, falling back to the core default. CLI workspace scripting accepts `--hotlist-store`, also falling back to the default. Each attaches after its fresh/restored constructor branches converge. CLI one-shot helpers do not read the ambient hotlist because they cannot dispatch or query it.

Attach loads the file transactionally. A failure does not prevent ordinary browsing: the shell records a hotlist diagnostic, leaves the store unavailable, and hotlist mutation refuses. Desktop forwards the diagnostic through its existing shell configuration diagnostics; TUI retains the reason alongside its other startup diagnostics. Every test harness pins the new path so tests never read or write the developer's real favorites.

### Extend the existing wire error and product loops

Add distinct API error kinds for hotlist syntax, unsupported version, and I/O/no-store failures; keep the existing `HotlistEntry` and `Query::Hotlist` shapes. Add `query hotlist` to the CLI workspace grammar.

The headless proof launches two CLI processes with one hotlist file and different session files, adds in the first, and queries/navigates in the second. The desktop proof adds through the real overlay, stops the native process, restarts against the same isolated store, and navigates through the restored entry.

## Risks / Trade-offs

- **Two processes write at the same instant** → atomic replacement prevents partial files and reload-before-upsert reduces stale overwrites, but no cross-process lock is added; this matches the current single-instance settings assumption.
- **A persisted provider path is temporarily unavailable** → keep the favorite and return the normal typed navigation error; never delete user data because a mount is offline.
- **A corrupt file would otherwise look like an empty hotlist** → attach returns a typed error and shells expose the reason; add refuses until the file is fixed.
- **A crash occurs during save** → sibling temp plus rename leaves the old or new complete file; a stale temp file is ignored on load and replaced by the next save.
- **VPath display is lossy for non-UTF-8 Unix names** → accepted as the same current limitation as session path persistence; no new path encoding is introduced here.

## Migration Plan

There is no existing durable hotlist to migrate. On first launch a missing file loads as empty; the first successful add creates v1 `hotlist.toml`. Rollback leaves the file unused but intact.

## Open Questions

None.
