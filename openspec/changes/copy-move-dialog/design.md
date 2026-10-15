## Context

Helm's operation engine already resolves the hard half of this problem well.
`ConflictPolicy` covers ask / overwrite / skip / rename / fail;
`ConflictDecision` deliberately excludes `Ask` so a frontend cannot "resolve" a
parked job by parking it again; `ResolveConflict` carries `apply_to_all`; and a
collision **parks** the job rather than throwing up a modal, so the queue and the
window keep working. `ARCHITECTURE.md` §5.4 and the `conflict-policy` spec make
never-silently-overwriting an absolute, re-checked at write time rather than
trusted from the pre-scan.

The workspace predecessors are shipped: operations was archived on 2026-09-09,
favorites on 2026-10-07, and TUI on 2026-10-11. This change extends their existing
band, drawer, details dialog and frontend consumers; it does not wait for an
operations redesign still in progress.

What is missing sits on either side of that core. Before a job exists, there is
no confirmation step: F5/F6 resolve to registered `file.copy` / `file.move`,
then execute through the desktop command gateway and core workspace handlers,
using the inactive pane as the default destination. `main.tsx`'s `ImportFiles`
dispatch is the native-drop route, not the F5/F6 interception point. After a
job parks, the user can pick `Rename` but not say *what to*, and a failure that
is not a collision cannot be answered at all — `ErrorPolicy` was fixed to
`Continue` or `Stop` at submit time.

Two design traditions answer the pre-flight question differently, and Helm has
to pick one deliberately rather than drift.

**Orthodox** (Norton lineage: Total Commander, Krusader, Far, Midnight
Commander, Double Commander, muCommander): F5 opens a dialog with the
destination pre-filled from the other pane. Because the field is a *full path*,
typing a new filename is rename-on-copy — no separate feature exists or is
needed. The dialog also hosts per-operation options (filters, queue-vs-run,
follow-symlinks).

**Modern GUI** (Explorer, Finder, Nautilus, Dolphin, Thunar): the action starts
immediately and the user is interrupted only on conflict. None of them offer
rename-on-copy; you copy and then rename, or you rename inline *at the conflict
prompt* (Nautilus and Dolphin do offer that, and Dolphin adds a "suggest new
name" affordance). Their conflict dialogs are richer than the orthodox ones —
both sides' size, date and often a preview, plus an explicit apply-to-all.

Neither tradition is wholly right. Orthodox gets rename-on-copy and a
confirmation step for free but adds a keystroke to every transfer. Modern is
faster for the common case and has better conflict presentation, but makes
"copy this as that" a two-step operation and — in Explorer's and Finder's case —
blocks the whole operation behind a modal.

## Goals / Non-Goals

**Goals:**

- Make F5/F6 behave the way an orthodox user expects: an editable destination,
  confirmed before anything moves.
- Make rename-on-copy expressible, both up front and at the moment of collision.
- Make a non-conflict failure answerable while the job waits, not only by a
  policy chosen before the failure was knowable.
- Adopt the better half of the modern tradition: show both sides of a collision
  so the decision is informed.
- Keep every existing safety guarantee, especially write-time re-checking and
  never-silently-overwrite.

**Non-Goals:**

- Replacing the non-blocking parked-job model with modal prompts.
- Queue reordering, run-now, pause-all, cancel-all, or a second clipboard model.
- A file-comparison or preview pane inside the conflict decision.
- Changing drag-and-drop's existing behaviour in this change (see Decision 3).

## Decisions

### Decision 1: Orthodox — F5/F6 open a pre-flight dialog

**Chosen:** F5 and F6 open a transfer dialog with the destination pre-filled
from the inactive pane and the path editable. Enter confirms; Escape abandons
without creating a job.

**Why:** Helm is a dual-pane orthodox manager with an F-key bar; every
convention it already follows comes from that lineage, and its users arrive from
Total Commander. More concretely, the editable full path is the *only* place
rename-on-copy can live without inventing a second command ("Copy As…") that no
orthodox manager has. Doing nothing keeps a transfer one keystroke, but leaves
"copy this file as that name" impossible.

**Alternative considered — modern (act immediately, add a separate "Copy As"):**
rejected because it contradicts the F-key model and would need a new command and
binding for a job the destination field already does.

**Alternative considered — act immediately, offer rename only at conflict:**
rejected because it makes renaming reachable only by *first colliding*, which is
backwards, and gives no chance to correct a mistargeted destination.

### Decision 2: The destination field is a path, and its shape decides rename

One field, holding a full path. Its interpretation follows the orthodox rule and
must be stated in the spec because it is the one genuinely subtle part:

- Multiple items selected → the path is a **directory**; every item keeps its
  own name. A trailing separator makes this explicit.
- One item selected → a path ending in a separator, or naming an existing
  directory, is a **destination directory**; anything else is a **new name for
  that item**.

This is what Total Commander does and what its users will predict. The risk is a
single-file copy to a directory that does not exist yet being read as a rename —
the spec must require that the dialog state which interpretation it is applying,
**before** confirmation, rather than surprising the user afterwards.

### Decision 3: Only F5/F6 open the dialog in this change

Drag-and-drop and any paste-style route keep dispatching directly. A dialog on
every drag would be intrusive, and the drop target is already unambiguous —
which is exactly the reasoning Directory Opus uses for making its prompt
opt-in per-route.

The dialog is therefore a property of the *invocation*, not of the operation.
The spec should say so, so a later change can add a modifier that inverts it
(shift-drop opening the dialog, or a setting that skips it for F5) without
re-litigating the model.

### Decision 4: A supplied name is a decision payload, not a new policy

`ConflictDecision::Rename` keeps meaning "let the engine derive a name".
Keep that `Copy` enum and its total `as_policy()` conversion unchanged. Add a
separate `Command::ResolveConflictNamed(NamedConflictResolution)` carrying
`job: JobId`, `name: String` and `expected_generation: Option<u64>`. A supplied
name answers one collision and has no unattended policy equivalent.

A supplied name is a destination like any other: it goes through the same
write-time collision re-check. Answering with `name: "notes.txt"` when
`notes.txt` also exists must park again, not overwrite. This is the highest-risk
part of the change, because it is the one place a new code path reaches the
write, and §5.4 is absolute.

`NamedConflictResolution` has no `apply_to_all` field; the Rust type makes the
combination unrepresentable. Give this new payload `serde(deny_unknown_fields)`
so JSON containing that field is refused too, without tightening legacy command
deserialization. Its optional generation defaults to `None`; see Decision 7.
The name is a single destination leaf, resolved beneath the parked item's
effective target parent. Reject empty names, `.` / `..`, separators and names
invalid for that provider; do not interpret it as a path or create directories.

### Decision 5: Failures park, using the machinery collisions already use

Add `ErrorPolicy::Ask`. A job submitted with it parks on a non-conflict failure
exactly as it parks on a collision, and is answered with a decision:

| Decision | Meaning |
| --- | --- |
| Retry | attempt this item again |
| Skip | record it failed, continue |
| Skip all | switch this job to `Continue` for the rest of its run |
| Abort | stop the job |

Reusing parking rather than inventing a second waiting state is what keeps the
queue, the drawer's attention count, the details dialog's Issues tab and the
recovery journal working without a parallel concept.

**Retry is the sharp edge.** A failure can leave a partial effect — a truncated
destination, a move whose copy succeeded but whose source delete failed. Retry
must therefore be defined per operation kind against the existing safety
contract, not as a blanket "run it again". Where an item cannot be retried
safely, the decision must not be offered — `OPERATIONS.md` is explicit that an
attractive but nonfunctional control is worse than none.

#### Retry safety contract (task 1.1; source of truth for task 3.2)

Retry means reattempting the **same unfinished plan item**, with its actual
source and effective destination (including any supplied name). It never means
resubmitting the job or rebuilding the original move. The engine must carry an
explicit failure stage and evidence that this attempt either made no public
mutation or fully restored its exact previous state. An error code, a plain
`Executed::Failed`, an absent undo receipt, or a successful `metadata` probe is
not that evidence. Unknown effect status makes Retry unavailable, with a reason;
Skip, SkipAll and Abort remain available for an item failure. The command must
also reject an unavailable Retry, regardless of what the frontend displays.

| Operation / failure point | Retry eligibility | Required proof or cleanup | Safe refusal |
| --- | --- | --- | --- |
| CopyFile, including the copy child of an expanded move: source read, staged write or failed atomic publication | Yes, when publication did not occur | The selected provider/path promises atomic publish; the failed handle has abandoned its staging, or the fast-copy failure guarantees the same. No unresolved overwrite stash may remain. | No Retry for a provider with uncertain publication outcome or unresolved staging/rollback. |
| CopyFile overwrite: failed publication | Yes only after complete rollback | Restore the exact owned `(provider, job, item, destination, tag)` backup. If publication succeeded before a later error, its proof and a confirmed guarded `Restored` outcome are required even to establish rollback. | No Retry for journal/checkpoint failure, rollback failure/refusal, missing proof, or uncertain stash state. Keep backup/mutation facts; never stash again over an unresolved backup. |
| MoveEntry / rename (also rename and multi-rename jobs): failure before mutation | Yes for a proven pre-mutation refusal | Record that rename was not invoked, or that the provider returned a refusal guaranteed to preserve both entries; restore any exact overwrite backup first. Expansion scan failure qualifies only before any copy/delete ran and after backup restoration. | An ambiguous remote rename result, post-rename journal error, or failed backup restoration has no Retry. Missing source plus present target never proves a completed move. |
| Expanded move: source Remove fails after copy completed | **No Retry in this change** | The current guard proves only that the copy phase had no failures/skips; it does not bind deletion to a source identity or prove a failed delete had no effect. Keep the completed copy checkpoint. | Skip leaves the landed copy and whatever source remains; Abort stops. Neither replays the copy, overwrites the destination, nor claims the move completed. A new guarded finish-delete operation is outside this change. |
| CreateDir / EnsureDir without replacement; CreateFile without overwrite | Yes only for a failure proven before creation/publication | `mkdir` must have failed without creating an entry, or the empty staged file must have been abandoned under atomic-publish guarantees. An existing directory merge remains its existing no-op behavior. | A lost response or an entry created before a later error is uncertain, not permission to create again or accept an unrelated occupant as our work. |
| CreateDir / EnsureDir replacing a file; CreateFile overwrite | Only a proven pre-mutation failure | Directory replacement currently deletes then creates; CreateFile does not share CopyFile's complete rollback path. After deletion, stash, publication or an uncertain result, no Retry is offered. | Preserve actual effect/backup information and offer Skip/SkipAll/Abort; do not infer safety from plain Failed. |
| PackMember group: input/encode/staged publication failure | Yes under the CopyFile atomic-publication/rollback conditions | Retry the same whole archive group, which publishes once, not each member separately. Preserve its member range and actual target. | Refuse for uncertain publication or unresolved overwrite backup; never append/re-publish an already completed group. |
| Permanent Remove, Trash (including grouped trash), or provider recursive-delete fallback | Only failures proven before the destructive call | A path translation/validation failure before delete/trash invocation can qualify. A returned error after invocation supplies no general no-effect guarantee and no stable identity guard. | No Retry after a possibly partial delete/trash. Retain any completed siblings and real trash receipts; missing entries are not an interactive retry success heuristic. |

Every permitted retry re-enters normal write-time collision handling. Retry
grants no overwrite permission and never turns a new occupant into our output;
only the job's actual conflict policy or a fresh conflict decision can authorize
replacement. A newly colliding supplied name must park again. A safety decision
must be revalidated when answered; stale job generations are rejected.

Implementation boundary (task 3.2): `Engine::resolve_failure_observed` writes one
synced format-6 `FailureResolved` record before publishing the answer. Abort
uses the existing terminal `Cancelled` stop semantics and finalizes every
drained pending failure once; SkipAll also finalizes already drained failures
and switches only this job to Continue. Retry retains an explicit requested
item/group until execution checkpoints it. Legacy pending records default to
Unknown proof and cannot acquire retry permission from a requested flag alone.
An accepted retry recovered after restart waits for explicit ResumeRecovered;
an unanswered failure remains directly answerable without that resume step.
The engine removes positively unlanded attempt announcements when parking,
while persisting the original announced-byte count; replay already starts from
Finished bytes, so answering after reopening never subtracts completed siblings.
Default fast-copy selection is unchanged: bare fast-copy errors remain Unknown.
Implicit policy-generated alternative names without durable retargeting also
remain unavailable for Retry; supplied names retain their durable exact target.

Park an Ask failure **before** finalizing its failure or completion checkpoint.
Successful retry records one completed item and one set of effects; an earlier
failed attempt must not block guarded move removals. Skip/SkipAll finalize the
failed item once; Abort preserves it and completed work in truthful counts.
Attempt progress must not add landed files or duplicate undo effects. Retain
real mutations while parked and after Skip/Abort, invalidating older undo slots
where required.

For parallel batches, stop dispatching new items and drain already running
siblings before parking. Retain **every** unresolved failure by its plan index;
present one deterministically and keep the rest pending. An answer belongs to
the parked item and generation, which may differ from the contiguous plan
cursor. Retry that item serially before resuming normal scheduling, without
replaying finished siblings. Keep unrelated queued jobs runnable. A pack group
retains its complete member range; move expansion must shift all indexed state
together.

Persist pending failure identity, effective paths/group, reason, retry evidence
and mutation/backup facts in the parked job's journal. Reopening must preserve
the decision without rerunning the failing action to rediscover it; invalid
recovered evidence leaves Retry unavailable. Journal infrastructure failures
remain fatal. Existing journal-after-effect recovery findings F18/F24/F25 are
outside this task; their copy/remove recognition is not interactive retry proof.

#### Current implementation evidence and required seams

Paths below are relative to the repo root; line numbers describe the baseline
read for task 1.1, not functionality already supplied by this change.

- `crates/helm-ops/src/plan.rs:862` (`expand_move`) builds copy items followed
  by guarded removals. `crates/helm-ops/src/engine.rs:5014` (`serial_step`) checks
  only job failures/skips for that guard. `runner.rs:383` invokes unconditional
  single-entry delete. Therefore cleanup cannot safely restart the whole move.
- `crates/helm-ops/src/runner.rs:1439` (`copy_bytes_generic`) abandons staged
  read/write failures and publishes via `finish_with_proof`.
  `crates/helm-vfs/src/provider.rs:1360` specifies atomic publish/tagged cleanup;
  honor the actual destination's `atomic_publish` capability. Fast-copy failures
  (`runner.rs:1360`, `copy_bytes`) must qualify independently.
- `crates/helm-ops/src/runner.rs:1218` (`restore_after_failed_publish`) restores
  stashed overwrite backups; `runner.rs:1252` (`rollback_published_overwrite`)
  requires a publication proof for guarded rollback, and `runner.rs:1311`
  emits `FailedWithMutations` on unsafe rollback. But `runner.rs:1323`
  (`stash_overwrite_backup`) can stash successfully and fail the subsequent
  journal checkpoint; `runner.rs:1570` can return plain Failed after a successful
  rename. `runner.rs:850` and `runner.rs:909` delete before mkdir, while
  `runner.rs:574` lacks CopyFile's overwrite rollback. These require explicit
  stage/effect classification, not a blanket mapping from Failed to Retry.
- `crates/helm-ops/src/engine.rs:4350` (`run_item`) is shared by serial and
  parallel execution, prepares exact backup ownership, and invokes the runner.
  `engine.rs:4632` (`checkpoint_item`) and `engine.rs:4873` (`settle_failure`)
  currently consume failures immediately: Ask needs parking before finalization.
  `engine.rs:5214` (`batch_step`) drains workers/selects the lowest parked index;
  Ask must retain all pending failures. `engine.rs:3340` and `engine.rs:4112`
  already bind collision answers to an item and run it serially first.
- `crates/helm-ops/src/journal.rs:950`, `:974`, `:1002` and `:1028` distinguish
  synced item/batch starts, batched move starts and deferred Finished records.
  `engine.rs:2770` discards recorded staging on reopen, but ignores discard
  errors; that alone is not retry clearance. `runner.rs:1070`
  (`recognise_own_publication`) is recovery-only byte comparison and records an
  irreversible effect; `runner.rs:407` (`already_removed`) is also recovery-only.
  Neither proves that an interactively failed move completed.
- `crates/helm-ops/src/runner.rs:171` defines Created, Relocated, Replaced,
  Trashed and Irreversible facts. `engine.rs:1160` (`record_undo_facts`) appends
  facts by item index, and `engine.rs:2161` (`arm_terminal_job`) builds the undo
  receipt or marks it unavailable. Pending failures/retries must preserve these
  facts once; an undo receipt is evidence of a mutation, not a retry token.

### Decision 6: Show both sides of a collision

The parked-job surfaces already know the existing destination's size and whether
it is a directory (`JobConflict` carries `existing_is_dir` and `existing_size`).
Presenting the incoming source's size and modification time beside the existing
one's is what makes overwrite-or-skip an informed choice, and is the one clear
advantage the modern managers hold over the orthodox ones. Whatever the engine
cannot report stays explicitly unavailable rather than blank.

### Decision 7: Headless callers can answer every parked decision

Keep the existing policy command and CLI grammar. Add separate named-collision
and failure commands; a headless subset limited to skip/abort would violate P2.
No new dependency, daemon or persistent observation token is needed.

| Entry point | Meaning |
| --- | --- |
| `queue resolve JOB --decision overwrite\|skip\|rename\|fail [--all] --queue DIR` | Existing `ResolveConflict`; `rename` derives a name; `--all` binds this job only. Existing grammar and `QueueSession::resolve` remain unchanged. |
| `queue resolve-named JOB --name NAME [--generation N] --queue DIR` | `ResolveConflictNamed`; `QueueSession::resolve_named` dispatches the named payload. No `--all` or `--decision` flag. |
| `queue resolve-failure JOB --decision retry\|skip\|skip-all\|abort [--generation N] --queue DIR` | `ResolveFailure`; `QueueSession::resolve_failure` dispatches a `FailureDecision`. No `--all` or `--name` flag. |

The new API command is `Command::ResolveFailure { job: JobId, decision:
FailureDecision, expected_generation: Option<u64> }`, with a defaulted optional
generation. `FailureDecision` is a `Copy` enum with exactly `Retry`, `Skip`,
`SkipAll`, `Abort`. SkipAll itself selects the remainder-of-this-job behavior;
there is no extra boolean. Clap rejects unavailable flag/value combinations
before opening the queue. The typed API cannot combine a supplied name with a
policy decision or apply-to-all. Update generated bindings and schema snapshots
with these additive command alternatives and `ErrorPolicy::Ask`; there is no
new `ConflictDecision` variant.

**Observation and mutation:** a provided `expected_generation` must match the
displayed job in the same engine lifetime. Under the jobs lock, check the job is
`AwaitingDecision`, its parked kind matches the command, the parked plan item is
still the answered item, and any supplied generation matches, before installing
the answer. Revalidate Retry's safety evidence there as well. An ordinary
`ResolveConflict` cannot answer a failure just because both share a job state.
Stale or wrong-kind answers leave paths, policies and pending decisions intact.
Preserve the existing observed-resolution fence; never replace a stale token
with a fresh query and silently retry the answer.

Omitted generations deliberately mean "answer this job's current parked item",
including for the new standalone queue verbs. This is a conservative
unobserved interface, not a promise about an earlier displayed item. Desktop
and TUI always send the generation they actually displayed; live workspace
clients can do the same. A queue command opens its own engine: a generation
printed by another process is **not** a durable/restart CAS token. Recovery must
restore the pending decision and evidence from Decision 5 before a standalone
answer is accepted; do not rerun work to reconstruct a missing prompt.

**Availability:** expose a typed `DecisionAvailability` with `Available` and
`Unavailable { reason: String }` in the parked item's query data. Report Retry
availability for the particular failure and supplied-name availability for the
particular collision; failure Skip/SkipAll/Abort remain available. Retain the
existing collision-only `JobInfo.parked_on` compatibility field, adding bounded
failure/availability data rather than putting a failure into `JobConflict`.
The query and mutation checks must agree, including after journal reopen.

Implementation boundary (task 3.3): shared `ParkedDecisions` distinguishes
`Collision(ConflictDecisions)` from `Failure(FailureDecisions)`, with named
fields containing `DecisionAvailability`. `Engine::job` exposes this set beside
the exact question; `pending_failures` also computes each failure's choices.
These query annotations are not journaled or used as replay permission. Retry
uses the same durable attempt predicate as live answers and recovery. Shared
API query/command routing, consumer mapping and schema regeneration remain 4.2.
Move expansion scan failures retain Retry only when the effective destination
equals the durable plan target; an unbound derived alternative has no Retry.
A synced ScanCoverage record follows every planned Item and commits that stored
plan if the following Planned record is torn. Recovery retains the original
plan and accepted scan answers instead of rescanning skipped sources.

An existing directory cannot be replaced by a collision answer. Derived Rename
is unavailable for a directory with planned descendants; the supplied-name
subtree transform remains available. Internal multi-rename staging destinations
cannot be retargeted while a later move reads their original path. Both named
and derived-name answers refuse there; unattended derived Rename fails closed.
After a failure or skip, dependent multi-rename moves are conservatively skipped,
retaining originals in their current source or owned temporary paths. Selected
LocalProvider projection also rejects Windows-invalid components using pure
name checks before the supplied answer is journaled.

**Headless product loop:** use the existing long-lived `helm-cli workspace`
stdin protocol. Submit Ask work with `command-nowait <JSON Command>`, poll
`query-api {"Job":{"job":ID}}`, then answer using that response's generation:

```text
command-nowait {"ResolveConflictNamed":{"job":7,"name":"report-v2.docx","expected_generation":12}}
command-nowait {"ResolveFailure":{"job":8,"decision":"Retry","expected_generation":15}}
```

The controller reads actual job ids/generations rather than hard-coding the
illustrative values. Poll through terminal completion before closing stdin.
Keep `command`'s existing settling/refusal behavior: it refuses a parked job;
`command-nowait` lets the script observe and answer instead. Prove named output
bytes and untouched colliding bytes; a re-collision must preserve both existing
destinations. For failure Retry, inject a recoverable provider fault through the
existing fixture/testkit seam, clear it, answer and assert exactly one completed
copy's bytes. Use separate binary runs for stale/refused answers (which exit
nonzero), asserting no filesystem change. Also exercise the new queue parser
verbs and their typed dispatch, and reopened pending decisions. A printed
success/state alone is insufficient evidence.

**Baseline source evidence (task 1.2):**

- `apps/helm-cli/src/lib.rs:1497`, `:9284`, `:9708`: `QueueAction`,
  `QueueSession::resolve`, `run_queue` parse and dispatch through `Command`;
  `:8640` opens a new engine, and `:9185` shows queried job/detail data.
- `apps/helm-cli/src/lib.rs:4276`, `:4912`, `:6106`: typed workspace directives,
  serde parsing and dispatch; `:5180` settles/refuses unfinished jobs.
- `crates/helm-api/src/lib.rs:654`, `:4680`, `:4740`: the existing command,
  small policy-compatible decision enum and `as_policy` conversion.
  `crates/helm-core/src/dispatch.rs:446` forwards the optional observation to
  `crates/helm-ops/src/engine.rs:3305`, which checks and installs under one lock.
- `crates/helm-core/src/keymap/default.rs:363`, `:365` bind F5/F6;
  `apps/helm-desktop/frontend/src/keys/resolver.ts:506` uses gateway `execute`;
  `coreCommandGateway.ts:73` sends `Execute`; core handlers live in
  `crates/helm-core/src/workspace/commands.rs:215`, `:226`. Extend this invocation
  route for pre-flight; preserve the native-drop `main.tsx:833` route.

Task 2.1 introduces `NamedConflictResolution` and its type/serde proof first.
Task 2.2 adds `Engine::resolve_conflict_named(id, name, expected_generation)`;
failure handling adds `Engine::resolve_failure(id, decision,
expected_generation)`. Neither accepts an apply-to-all boolean. Introduce the
new `Command` variants in task 4.2 together with real dispatch and all consumers:
`helm-testkit` depends on `helm-core`, so an earlier command addition would break
even engine integration-test builds. Track that wiring explicitly until the
actual CLI product loop passes; do not install temporary no-op handlers.

## Risks / Trade-offs

- **A supplied name is a new path to a write** → it must re-check at write time
  like every other destination, and the conformance suite that proves "no code
  path bypasses the check" must cover it explicitly. Treat this as the change's
  highest-risk requirement.
- **Retry can double-apply a partial effect** → apply Decision 5's matrix and
  explicit failure-stage evidence in both serial and batch execution. In
  particular, a move's source-cleanup failure has no Retry in this change.
- **An extra keystroke on every transfer** → Enter confirms, so the common case
  stays two keystrokes. The escape hatch (a setting or modifier to skip the
  dialog) is deliberately deferred, not designed away.
- **Single-file rename ambiguity** → the dialog must show which interpretation
  it will apply before the user confirms.
- **Exhaustive consumers break** → `helm-cli` and `helm-tui` match shared enums
  exhaustively; that is by design and the compiler will find them. The CLI needs
  a non-interactive spelling of the new decisions, or it can no longer answer a
  parked job the engine can produce.
- **Shared shipped surfaces** → extend the archived operations redesign's
  existing band, drawer and details dialog, and update the CLI and TUI consumers
  shipped since that design was written.

## Open Questions

1. **Resolved:** no setting/modifier bypass in this change. Every F5/F6 request
   opens pre-flight; a future bypass is separately scoped.
2. **Resolved:** keep the dialog minimal: destination and transfer summary.
   Filters, queue-vs-run and follow-symlinks are separately scoped additions.
3. **Resolved by task 1.1:** a move's copy child may retry under Decision 5's
   atomic-publication/rollback rules. After copy has landed and source removal
   fails, withhold Retry; Skip/SkipAll/Abort retain completed effects. Do not
   recopy or introduce a finish-delete action without a separate safe identity
   and effect contract.
4. **Resolved by task 1.2:** full headless answers are required. Preserve
   ordinary decisions/`--all`, add separate supplied-name and failure routes,
   and use the existing live workspace protocol for observed-generation loops
   (Decision 7).

## Destination preflight and confirmed submission boundaries (tasks 4.1–4.2)

Confirmed submission (task 4.2) carries the capture, displayed destination text
and displayed Directory/ExactPath interpretation. It performs a fresh admitted
probe outside the workspace lock, then checks capture, chosen scope, input
revision and mount routing again before accepting one deferred job. A changed
interpretation refuses explicitly; a successful confirmation consumes the
capture. Refusal leaves the capture editable. Validation results are display
facts rather than cached destination authority.

Exact CopyTo/MoveTo requests retain the Copy/Move kind, raw journal paths and
strict destination publication through planning, move expansion and recovery.
Pure provider projection rejects an invalid exact root before enqueue and
invalid appended descendants before tree writes. A typed target grants no
overwrite authority; only an observed later ordinary Overwrite answer can do so.
Format 6 is declared before these new Submitted shapes even under Continue.
Directory-only legacy requests retain their existing interpretation. The shared
wire additions preserve old command shapes and default missing new JobInfo
fields conservatively; generated clients must be rebuilt with the updated
schema. This evolves the current unshipped API without changing persisted
settings/session versions.

The same format 6 also carries lossless native-component overlays in journal
paths and undo effect paths, using the existing platform codec. Unicode records
keep their previous shape and ordinary format declaration; historical inexact
paths remain refused. Every writer declares format 6 before its first raw path,
including a raw child first discovered in an ordinary Continue transfer's plan
or effects. Readers refuse pre-6 overlays and malformed/foreign encodings,
including legal escaped JSON key spellings, without using lossy display text.
This shared serializer repair also removes the old raw-directory receipt failure;
it does not change provider ownership of native filename legality.

Captured source scope includes a shared mount-routing revision, so a nested
mount change invalidates both later validation and an already-prepared result.
Provider work runs outside workspace/queue locks, with one outstanding probe
and one retained capture per workspace.

Native directory containment uses read-only canonical folder evidence. Virtual
paths reject observable symlink ancestors. Separate provider handles are not
evidence of disjoint storage: directory preflight needs native canonical paths
on both sides or matching positive provider-owned storage namespace identities.
Without that evidence it returns typed `IdentityUnavailable`, including
non-native cross-provider directory requests whose roots cannot be compared.
Missing or different identity keys do not establish disjointness. Object IDs
are compared only within the same provider handle. Same-provider virtual
transfers and cross-provider files remain usable; validation grants no overwrite
authority, and direct transfer routes retain their existing behavior.
