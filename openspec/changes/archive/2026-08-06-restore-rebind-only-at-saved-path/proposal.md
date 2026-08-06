## Why

A restored tab whose saved directory cannot be opened falls back to the caller's safe local root —
correct, and specified. But it then applies the **cursor and selection basenames saved for the
directory it did not open**. If the safe root happens to contain a file of the same name, Helm starts
with the cursor on a different file than the one the user left it on, and with entries selected that
they never selected.

That is a wrong-file-under-the-cursor hazard at the moment of launch, which is exactly when a user is
most likely to press a key from muscle memory. `Shift+Del` deletes what the cursor names.

The trigger is ordinary: an unmounted volume, a removed directory, a remote that is gone, a path
saved on another machine. Collisions are likelier than they sound, because the fallback root is
usually the launch directory and the names in question are whatever the user was last working on —
`src`, `README.md`, `target`, `notes.txt`.

Filed as **F66**. Found by the `fix-stale-entry-id-targets` final review while checking whether a
restored cursor could ever land on a file other than the one persisted. Within a directory it cannot
— that change guarantees it. Across a fallback it can, and that is a different mechanism: the ids are
genuinely current, it is the **directory** that changed underneath the names.

## What Changes

- **A restored tab rebinds only when it opened the directory the names were saved for.** When it
  falls back, the saved cursor and selection are discarded rather than applied to a different
  listing.
- **Two ways to end up somewhere else, and both must count as a fallback:** the saved path failed to
  open, *or* it never parsed (an empty or malformed path already resolves to the safe root before any
  open is attempted, so a naive "did we open what we preferred?" check reports a match).
- **The spec says so.** The restore requirement currently reads as two independent clauses — fall back
  per tab, and rebind by basename — with nothing tying them together. It gains the clause that does.

**Not changing:** the fallback itself, history seeding (a history stack is a list of paths, not names,
so it is unaffected by which directory opened), the saved sort and hidden-entry visibility (view
preferences, not entry identity), or anything about the epoch guard.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `workspace-session`: the "Workspace restores from the session store on open" requirement gains the
  condition that the basename rebind applies only to a tab that opened its saved path.

## Impact

- **`crates/helm-core/src/workspace/session_persist.rs`** — the restored-tab constructor, one call
  site.
- **Not changed**: `helm-core`'s rebind machinery (`Tab::set_pending_rebind` /
  `try_rebind_pending`), the session file format, `helm-api`.
- **Findings**: closes **F66**.
- **Related decisions**: ADR-0054 (session cursor and selection restore by basename) — this narrows
  *when* that restore applies without changing how it works.
