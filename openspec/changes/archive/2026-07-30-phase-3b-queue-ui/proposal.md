## Why

Phase 3A-ii built a crash-safe operation engine and proved it through `helm-cli`,
but the desktop shell still refuses every write and job command. The refusal is
structural and intentional: a shell that can start a job it cannot show progress
for, and that parks on a conflict it cannot display, is worse than one that does
not start it. Phase 3B removes that refusal by giving the Phase 2B shell a queue
UI — progress strip, job panel, hybrid conflict card, and the minimal name
prompts mkdir/rename need — so F5/F6/Shift+Delete/F7/Shift+F6 finally reach the
engine under a long-lived session.

## What Changes

- **New: desktop queue UI.** An always-on progress strip (client-side aggregate
  from `Query::Jobs`), an expandable job panel (list + pause/resume/cancel), and
  a hybrid conflict card that auto-opens when a job parks on `Ask` and remains
  reachable from the panel if dismissed.
- **New: minimal name prompts.** Before dispatching `file.mkdir` / `file.rename`,
  the shell asks for a name; Esc cancels with no job. Copy/move/delete go
  straight to the engine under `ConflictPolicy::Ask`.
- **Unlock desktop writes.** `ShellState::open` attaches the engine to a default
  journal directory (platform data dir, overridable by `HELM_QUEUE_DIR`). The
  structural `refuse_writes` bridge guard is removed. The `no_write_path`
  regression guard is re-anchored to prove file.* submits a job once the engine
  is attached.
- **Startup recover = show and wait.** Reopening the journal surfaces abandoned
  jobs in the panel; they do **not** auto-resume. Resume is an explicit user
  action.
- **Wire: `ResumeRecovered`.** Closes FINDING-7 — `helm-cli queue recover
  --resume` today reaches the engine by a direct call the desktop cannot share
  over the bridge. The command becomes a first-class `Command` with a registry
  entry and API snapshot bump.
- **Event wiring.** Solid stops ignoring `JobUpdated`; it invalidates job
  queries the same way listing invalidation already works. Statusbar drops the
  “navigator only” copy.

**Explicitly not in this change:**

- Trash / binding `F8` / `Delete` (still means recycle-bin to a TC user).
- Shift+F4 new file; provider fast paths; Phase 2B-ii polish; helm-tui.
- Chunk-level resume; a core aggregate-progress query; engine concurrency > 1.
- Soft refusal of DOS/trailing-dot names under `\\?\`.

## Capabilities

### New Capabilities
- `queue-ui`: desktop progress strip, expandable job panel, hybrid conflict
  card, mkdir/rename name prompts, default journal path resolution, and the
  show-and-wait recover-on-startup policy.

### Modified Capabilities
- `file-panel`: drops the “navigator until queue UI / structural refuse”
  requirement; desktop file.* chords reach the engine once the queue UI exists.
- `desktop-shell`: shell attaches the operation engine at open; bridge no longer
  refuses Category::File or job commands; status copy updates.
- `frontend-api`: adds `Command::ResumeRecovered`; documents that GUIs submit
  under `Ask` and consume `JobUpdated` as invalidation.
- `command-registry`: registers `ResumeRecovered` (and any id the registry needs
  for recover-resume).
- `queue-persistence`: clarifies long-lived-session recover semantics —
  reopen-without-auto-resume is the desktop default; explicit resume is required.
- `conflict-policy`: GUI hybrid card is a valid Ask consumer (park → query →
  `ResolveConflict`); no engine prompt callbacks.

## Impact

- **Apps:** `helm-desktop` (Rust attach + lift refuse; Solid strip/panel/card/
  prompts); acceptance / Playwright product loop for F5 + conflict + restart.
- **Crates:** `helm-api` / `helm-core` / `helm-ops` for `ResumeRecovered`;
  possibly `helm-platform` for a portable data-dir helper.
- **CLI:** can switch `--resume` onto the new command (closes the direct-engine
  hole) without changing user-facing flags.
- **Guards that flip by design:** `apps/helm-desktop/tests/no_write_path.rs`,
  file-panel / desktop-shell specs that currently require refusal, keymap/
  registry / API snapshots if the new command lands.
- **Docs:** `docs/running-helm.md`, `docs/MVP-PLAN.md` status for 3B.

## Decision record

This change is recorded as ADR-0023 (`docs/adr/0023-desktop-owns-queue-location-and-attaches-engine.md`)
and ADR-0024 (`docs/adr/0024-recovered-jobs-show-and-wait-resume-recovered.md`).
