## Why

A file command dispatched in the window between a `Rescan` and the next cursor or selection command
resolves its targets from **superseded `EntryId`s**, and acts on whatever files now occupy those
numeric slots. The user asked to delete `notes.txt` and Helm deletes something else. This is
reachable on `master` today, it needs no unusual input, and `file.delete_permanent` is recursive and
unrecoverable.

The rule is already written down — ADR-0011 ("`EntryId` stability is scoped to one enumeration;
holders reconcile by epoch"), and the `selection-model` spec's "Selection resets when entry ids are
reassigned". The reconciliation that enforces it (`Tab::sync_enumeration_epoch`) is **lazy**: it is
reached only from `Workspace::active_tab_mut`, which only cursor, selection and navigation command
bodies call. Target resolution goes through `Workspace::chosen_paths` / `Workspace::cursor_path`,
which take `&self`, read the immutable `active()` accessor, and so never reconcile. `EntryId` is a
bare slot index with no generation tag, so a stale id does not fail — it silently aliases.

Filed as finding **F60**, severity blocker. Found while adjudicating an unrelated staleness guard in
`phase-7-ii-config-ui`; it is not that slice's defect and not caused by it.

## What Changes

- **Target resolution refuses stale ids.** `Workspace::chosen_paths` and `Workspace::cursor_path`
  compare the tab's cached enumeration epoch against its session's before reading cursor or
  selection. When they disagree, the ids belong to a superseded enumeration and are treated as
  absent — the command is refused with the existing typed `CoreError::NothingChosen` rather than
  resolving to aliased paths. No new error variant, no new wire shape.
- **The fix covers the query path, not just commands.** `Query::CursorPath` resolves through the
  same `cursor_path` and is exposed to the same aliasing today.
- **Every consumer of the two resolvers is covered at once**: `file.copy`, `file.move`, `file.trash`,
  `file.delete_permanent`, `file.pack`, `file.rename`, `file.copy_path`, multi-rename's preview and
  commit, `view.open`, `file.edit`, and quick view.
- **No signature churn.** The check is a comparison, not a mutation, so neither resolver needs
  `&mut self` and no caller changes. This is deliberate — see `design.md`; the alternative was
  considered and rejected because it cannot fix the query path.
- **Not a behaviour change anyone can have depended on.** The only behaviour removed is "act on a
  file the user did not choose".

## Capabilities

### New Capabilities

None. This closes a gap between existing requirements and the implementation.

### Modified Capabilities

- `selection-model`: the "Selection resets when entry ids are reassigned" requirement is
  strengthened from *the state is eventually cleared* to *no reader may resolve a superseded id* —
  the reset must hold for whoever looks next, including a reader that never touches the mutable
  path.
- `command-registry`: the selection-or-cursor rule shared by the file commands gains its missing
  clause — a command whose targets would come from a superseded enumeration is refused, and submits
  no job.

## Impact

- **`crates/helm-core/src/workspace/commands.rs`** — `chosen_paths` and `cursor_path` gain the epoch
  check.
- **`crates/helm-core/src/workspace/tab.rs`** — a read-only accessor for the tab's cached epoch (the
  field exists; nothing outside `sync_enumeration_epoch` can currently read it).
- **Not changed**: `helm-api` (no wire change — the refusal is an existing typed error),
  `EntryId`'s representation, and `Tab::sync_enumeration_epoch`'s existing lazy clear, which stays
  as the eager-cleanup path for cursor and selection commands.
- **Findings**: closes **F60**.
- **Governing decision**: ADR-0011. This change makes the implementation conform to it; it does not
  amend it.
