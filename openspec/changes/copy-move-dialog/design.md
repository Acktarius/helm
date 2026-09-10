## Context

Helm's operation engine already resolves the hard half of this problem well.
`ConflictPolicy` covers ask / overwrite / skip / rename / fail;
`ConflictDecision` deliberately excludes `Ask` so a frontend cannot "resolve" a
parked job by parking it again; `ResolveConflict` carries `apply_to_all`; and a
collision **parks** the job rather than throwing up a modal, so the queue and the
window keep working. `ARCHITECTURE.md` §5.4 and the `conflict-policy` spec make
never-silently-overwriting an absolute, re-checked at write time rather than
trusted from the pre-scan.

What is missing sits on either side of that core. Before a job exists, there is
no step at all: `main.tsx` dispatches `ImportFiles` the moment F5 is pressed,
with `destination` taken from the inactive pane and `conflict: "Ask"`. After a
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

`ConflictDecision::Rename` currently means "let the engine derive a name".
Adding a user-supplied name as a payload on the decision — rather than a new
`ConflictPolicy` member — keeps the invariant that `ConflictPolicy` describes
what a job does *unattended*, while `ConflictDecision` describes what a human
answered *once*. A supplied name is meaningless unattended, so it must not be
expressible as a policy.

A supplied name is a destination like any other: it goes through the same
write-time collision re-check. Answering `Rename("notes.txt")` when
`notes.txt` also exists must park again, not overwrite. This is the highest-risk
part of the change, because it is the one place a new code path reaches the
write, and §5.4 is absolute.

`apply_to_all` and a supplied name are mutually exclusive: one typed name cannot
answer many collisions. The type should make that unrepresentable rather than
validated at runtime.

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

### Decision 6: Show both sides of a collision

The parked-job surfaces already know the existing destination's size and whether
it is a directory (`JobConflict` carries `existing_is_dir` and `existing_size`).
Presenting the incoming source's size and modification time beside the existing
one's is what makes overwrite-or-skip an informed choice, and is the one clear
advantage the modern managers hold over the orthodox ones. Whatever the engine
cannot report stays explicitly unavailable rather than blank.

## Risks / Trade-offs

- **A supplied name is a new path to a write** → it must re-check at write time
  like every other destination, and the conformance suite that proves "no code
  path bypasses the check" must cover it explicitly. Treat this as the change's
  highest-risk requirement.
- **Retry can double-apply a partial effect** → define retry per operation kind
  against the existing cleanup and journal semantics; do not offer it where it
  cannot be made safe.
- **An extra keystroke on every transfer** → Enter confirms, so the common case
  stays two keystrokes. The escape hatch (a setting or modifier to skip the
  dialog) is deliberately deferred, not designed away.
- **Single-file rename ambiguity** → the dialog must show which interpretation
  it will apply before the user confirms.
- **Exhaustive consumers break** → `helm-cli` and `helm-tui` match these enums
  exhaustively; that is by design and the compiler will find them. The CLI needs
  a non-interactive spelling of the new decisions, or it can no longer answer a
  parked job the engine can produce.
- **Two changes touching one surface** → `workspace-operations-redesign` owns
  the band, drawer and details dialog and is mid-implementation. Landing this
  first would collide; sequencing after it is a constraint, not a preference.

## Open Questions

1. Should a setting or modifier skip the pre-flight dialog for F5/F6? Deferred,
   but the spec should not make it hard to add.
2. Should the dialog host per-operation options (a filename filter, queue-vs-run,
   follow-symlinks) as Total Commander's does, or stay minimal? Minimal is
   proposed; each option is separately justifiable later.
3. Is `Retry` safe for `move` once the copy has landed but the source delete has
   failed, or should that case offer only "keep both / finish the delete"? Needs
   a read of the existing move cleanup semantics before the spec fixes it.
4. Does the CLI need `apply_to_all` and supplied names, or is a non-interactive
   subset (skip / abort) sufficient for a headless caller?
