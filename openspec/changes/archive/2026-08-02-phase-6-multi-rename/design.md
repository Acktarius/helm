## Context

`file.rename` submits `JobRequest::Rename` for the cursor entry only. Copy/
move/delete already model “one user action = one job with many items.” Phase
3a deferred undo because multi-rename needs an inverse-operation model.
MVP-PLAN 6e and ARCHITECTURE §7.1 bind Ctrl+M to the multi-rename tool.
VFS `rename` is already provider-generic (local, archive, SFTP).

## Goals / Non-Goals

**Goals:**

- Core-owned live preview: search/replace, counters (`[C]` + start/step/width),
  case transforms (none/upper/lower/title) over selection basenames.
- Apply as **one** `JobRequest::MultiRename` through the Engine; ordered
  `MoveEntry` items; temporary names when a destination is still occupied by a
  participant.
- Undo = one reverse `MultiRename` job from a workspace single-slot undo
  record; harness-verified.
- Commands + Ctrl+M; helm-cli; spine + green `forge e2e run`.

**Non-Goals:**

- Regex scripting; TC full multi-rename UI chrome; general undo for copy/move;
  cross-directory rename; silent overwrite.

## Decisions

### 1. Preview in helm-core (pure)

**Chosen:** `multi_rename` module computes `PreviewRow` list from ordered
source basenames + `MultiRenameRules`. No VFS writes. Collision detection:
duplicate destinations, empty/invalid names, and destinations that already
exist and are **not** among the sources being renamed.

**Rejected:** Preview-only in CLI (would fork semantics from UI later).

### 2. `JobRequest::MultiRename { pairs }`

**Chosen:** Explicit ordered `(from, to)` pairs. Scan expands to `MoveEntry`
items. When applying `a→b` would hit a still-present participant source `b`,
insert unique temps (`.helm-mr-<n>`) then finals — still one job. Conflict
policy Fail; apply command refuses if preview has Collision/Invalid.

**Rejected:** N separate Rename jobs; core looping rename outside the engine.

### 3. Undo = reverse MultiRename job

**Chosen:** On successful apply, workspace stores inverse pairs (one slot;
newer apply replaces). `file.multi_rename.undo` submits reverse MultiRename.
Stale/missing → typed error. No general undo stack.

**Rejected:** Journal-driven automatic undo of all ops (out of scope);
in-process reverse without a queued job (breaks “undo as one queued op”).

### 4. Commands and Ctrl+M

| Command | Role |
| ------- | ---- |
| `file.multi_rename.preview` | Recompute preview for selection + rules |
| `file.multi_rename.apply` | Validate + submit MultiRename; arm undo |
| `file.multi_rename.undo` | Submit reverse MultiRename |

**Ctrl+M** → `file.multi_rename.preview` (opens tool / returns preview headless).
Apply/undo are explicit commands (CLI flags / workspace exec).

### 5. CLI product loop

`helm-cli multi-rename` with `--search` / `--replace` / `--counter-start` /
`--counter-step` / `--counter-width` / `--case` over paths (or cwd selection
via workspace). E2e: create files → apply → assert new names → undo → assert
originals on FakeVfs or temp dir through real stack.

### 6. Transform semantics (basic)

- Search/replace: literal substring replace on the full basename (first
  occurrence or all — **all** non-overlapping for MVP).
- Counter: replace `[C]` in the replace template / pattern field with a
  zero-padded integer advancing per row in selection order.
- Case applied after search/replace + counter expansion.
- Unchanged names are allowed in preview (`Unchanged`) but apply may skip
  no-op pairs.

## Risks / Trade-offs

- [Cycles / swaps among participants] → Temp-name phase in the same job.
- [Collision with existing non-participants] → Preview Collision; apply refuses.
- [Partial apply then undo] → Undo records only successful apply completion;
  mid-job cancel leaves engine cancel semantics (no orphan temps: temps are
  intermediate items; cancel must not leave stranded temps — prefer planning
  temps only when needed and cleaning on cancel like other jobs, or fail the
  job closed). Document: cancel mid MultiRename follows existing cancel
  invariants; undo slot armed only on clean completion.
- [Unicode case] → Use Rust `to_uppercase`/`to_lowercase`; title = first char
  upper + rest lower per basename segment.

## Migration Plan

Greenfield. Unbound Ctrl+M → bound. Archive → ADR for MultiRename + undo slot.

## Open Questions

None — user waived approvals; recommended design locked.
