# 0109. Single rename is one captured inline edit intent

- **Status**: Accepted
- **Date**: 2026-09-11
- **Area**: Core, wire API, desktop, CLI, TUI
- **Related**: ADR-0011; ADR-0044; ADR-0097; ADR-0104; ADR-0106; ADR-0107; [ADR-0108](0108-pane-item-activation-is-file-activate.md); [pane-inline-rename archive](../../openspec/changes/archive/2026-09-11-pane-inline-rename/); `openspec/specs/inline-rename/spec.md`; `openspec/specs/desktop-shell/spec.md`

## Context

`Shift+F6` opened a modal name prompt with an **empty** field, so renaming
`beta.txt` meant retyping the whole name while looking away from the row. The
prompt also closed before dispatch, which is why a core refusal surfaced only
as a statusbar string after the user had already lost their draft.

Underneath, `file.rename` took `NameArgs { name }` and resolved its source with
`cursor_path()` at submit time. That is correct for a keystroke but wrong for
an editor: the row the user opened the editor on can leave the render window,
be replaced by a different object at the same index, or simply not be the
cursor row at all when the editor was opened from the context menu.

The neighbouring `pane-item-activation` change had already established the
pattern for acting on an explicitly validated rendered target
(`FileActivateArgs`: optional `index`/`generation`/`source_id`/`pane`/`tab`
resolved through `ListingSession::resolve_context_row`), and ADR-0107 had
established that operation intent is reconciled against verified identities
rather than positions.

## Decision

Ship **one captured edit intent** for a single rename, and make the filename
cell its editor.

- `file.rename` takes a dedicated `RenameArgs`: `name` plus optional
  `index`/`generation`/`source_id`/`pane`/`tab` and an opaque `entry_token`.
  A dedicated type rather than an extension of `NameArgs`, because `NameArgs`
  is shared by `file.mkdir`, `file.pack` and `file.create` and a rename-only
  concept would leak into their public schemas. Omitting every selecting field
  keeps the historical cursor-entry meaning byte for byte.
- `file.rename` answers `QueryResult::JobQueued`, the shape `Command::SubmitJob`
  already returns. An editor that cannot name the job it queued cannot follow
  it to a terminal outcome, and the first implementation of this change shipped
  exactly that bug: an invisible draft stuck in `submitting` blocked every
  later rename in the session.
- Core mints an opaque per-object token onto the listing row
  (`Row::entry_token`, from the provider's `ObjectIdentity` where available,
  else enumeration epoch plus slot insert stamp). A frontend carries it back
  with the draft; core re-derives it under the same lock hold that resolves the
  row and refuses a recycled slot with `ContextScopeStale`. A basename or an
  index is never identity evidence.
- Reattachment after refresh is answered by a **read-only** query
  (`Query::RenameTargetValidate`). Validating "is this still the same object"
  must not place the cursor or replace the selection, which is what
  `select.context_prepare` does; reusing it as a probe silently destroyed
  unrelated marks.
- The desktop shell owns **one** draft per workspace, with visible
  `Resume rename` / `Discard`. Click-away, row recycling and pane/tab
  navigation suspend it; nothing commits or discards it implicitly. Only a
  clean job outcome clears it; a failure or a skip returns the text with a
  stated reason. Late collisions stay with the existing Ask policy and the
  existing conflict card — no second conflict surface.
- Batch rename is untouched: `Ctrl+M` remains a separate preview dialog, and
  marks never turn a single rename into a batch.

## Alternatives considered

- **Extend `NameArgs`** — leaks rename-only identity into mkdir/pack/create's
  public arg schemas and their registry snapshot.
- **Keep resolving the source at submit time (`cursor_path`)** — renames
  whatever the cursor moved to while the editor was open; the bug this change
  exists to prevent.
- **Reuse the `ContextScope` token (`select.context_prepare`)** — it carries a
  count, a name and a selection revision, and preparing it **mutates** cursor
  and selection. Wrong evidence and a side effect.
- **Compare basenames after refresh** — a same-index, same-basename
  replacement is indistinguishable by name; the spec's "recycled row cannot
  steal a draft" scenario is exactly that case.
- **Persist the draft across restarts** — a session format for a transient
  edit; one bounded in-memory draft is enough.
- **Chosen** — one `RenameArgs` intent with opaque object identity, a
  read-only validation query, and one shell-owned draft.

## Consequences

### Positive

The editor targets the row the user opened, survives a refresh or refuses
honestly, and never silently renames a replacement. Validation cannot destroy
marks. Enter in the editor renames once and cannot launch the file — the
`pane-item-activation` Enter ownership question is settled by the input
consuming the key. Users see refusals inline, with their draft intact.

### Negative

One new public field (`Row::entry_token`) and one new query/result pair on the
wire, both snapshotted. The shell holds draft state it did not hold before.
The `\` refusal in the basename grammar is deliberately cross-platform: it is a
legal filename character on Linux and a separator on Windows.

### Neutral

`file.mkdir` and `file.create` keep the existing name dialog. F2 is not bound.
Slow-click-to-rename is not implemented. Inline editing is desktop-only; the
CLI and TUI keep the cursor-entry contract.

## References

- Archive: `openspec/changes/archive/2026-09-11-pane-inline-rename/`
- Promoted specs: `openspec/specs/inline-rename/spec.md`,
  `openspec/specs/desktop-shell/spec.md`
- Native audit and fix verification: `docs/reports/pane-audit-2026-09-09/`
