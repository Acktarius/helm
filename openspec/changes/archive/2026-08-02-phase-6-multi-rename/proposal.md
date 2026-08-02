## Why

Phase 6 MVP requires **Ctrl+M multi-rename** (basic): transform a selection of
names with search/replace, counters, and case transforms; show a live preview;
apply as **one** queued operation; undo as **one** reverse queued operation.
Single-file `file.rename` (Shift+F6) cannot do batch transforms, and Phase 3a
explicitly deferred multi-rename undo to this slice.

## What Changes

- Add **multi-rename** capability: core preview (rules → rows), engine
  `JobRequest::MultiRename` applying ordered VFS renames (temps when needed),
  workspace undo slot with reverse batch job.
- Register commands `file.multi_rename.preview`, `file.multi_rename.apply`,
  `file.multi_rename.undo`; default keymap **`Ctrl+M`** → preview.
- `helm-cli multi-rename` one-shot + workspace `exec` for apply/undo product
  loop; FakeVfs harness verifies undo restores originals.
- Docs + MVP-PLAN 6e; ADR at archive.

**Not in this change:** regex-programmable rename scripting, desktop/TUI
dialog chrome, general undo stack for all ops, cross-directory batch rename.

## Capabilities

### New Capabilities

- `multi-rename`: Preview transforms on selection; apply as one Engine job;
  single-slot undo via reverse MultiRename job; CLI + e2e harness.

### Modified Capabilities

- `operation-engine`: First-class `MultiRename` job request (many rename items,
  one user action).
- `command-registry`: Register multi-rename preview / apply / undo commands.
- `keymap`: Bind `Ctrl+M` → `file.multi_rename.preview`.
- `helm-cli-ls`: One-shot `multi-rename` subcommand exercising apply (+ undo
  path via workspace exec or flags).

## Impact

- **Crates:** `helm-ops` (job/plan/runner/journal), `helm-core` (preview,
  commands, undo slot, keymap), `helm-cli` (+ e2e), docs / MVP-PLAN.
- **Downstream:** frontends later bind Ctrl+M to a dialog that calls preview/
  apply; P2 done via CLI/core.
- **Deps:** none new.

## Decision record

This change is recorded as ADR-0045
(`docs/adr/0045-multi-rename-one-job-reverse-undo.md`) — multi-rename preview
in core; apply as one `JobRequest::MultiRename` (temps for participant
occupancy); undo as one reverse MultiRename job from a single-slot workspace
record; Ctrl+M → preview; CLI/core P2 before UI chrome.
