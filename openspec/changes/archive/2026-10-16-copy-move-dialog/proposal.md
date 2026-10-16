## Why

Helm is an orthodox file manager — dual pane, F5 Copy, F6 Move — but F5 does not
behave like one. Its F5/F6 registered `file.copy` / `file.move` commands execute
immediately through the command gateway, defaulting to the other pane's
directory, so there is no way to copy
`report.docx` as `report-v2.docx`, no way to correct a mistargeted destination
before bytes move, and no way to review what is about to happen. Every orthodox
manager users arrive from — Total Commander, Krusader, Far, Midnight Commander,
Double Commander, muCommander — opens an editable destination field on F5, and
because that field holds a full path, rename-on-copy comes free.

The gap is wider than the missing dialog. When a job does hit trouble, the
engine's answers are already good — a collision parks the job and surfaces a
Review action instead of blocking the app — but the user cannot supply a name at
that moment (only accept an engine-derived one), and a non-conflict failure
cannot be answered at all: `ErrorPolicy` is fixed at submit time to continue or
stop, so a transient network error on an SMB or SFTP mount aborts or silently
skips work that a single retry would have completed. That matters now because
network mounts are becoming a primary path.

## What Changes

- Add a **pre-flight transfer dialog** to F5/F6: an editable destination that
  accepts a full path, so a single-item transfer can be renamed in place, plus a
  visible summary of what is about to move and where. It is the confirmation
  step orthodox users expect, and the only place a rename-on-copy can be
  expressed.
- Let a user **supply their own name** when resolving a collision, rather than
  only accepting the engine's deterministic derived name.
- Make **non-conflict failures answerable**: retry, skip, skip-all and abort,
  decided while the job is parked, instead of only at submit time.
- Show **both sides of a collision** — size and modification time of the
  existing destination and the incoming source — so the decision is informed.
- Keep the existing non-blocking model. A parked job SHALL NOT block the queue,
  the window, or other jobs, which is already better than the modal prompts in
  Explorer and Finder, and is not up for renegotiation.
- Add separate supplied-name and failure-resolution alternatives to the shared
  command union; keep existing `ConflictDecision` and `ResolveConflict` working.
  `ErrorPolicy` gains an `Ask` member, so callers that
  exhaustively match it must handle the new arm.

Deliberately **not** in this change: queue reordering, "run now", pause-all or
cancel-all, a second clipboard model, or any change to what
`ARCHITECTURE.md` §5.4 guarantees about never silently overwriting.

## Capabilities

### New Capabilities

- `transfer-request`: the pre-flight step between pressing F5/F6 and a job
  existing — how a destination is proposed, edited, validated and confirmed;
  when a single item may be renamed by editing that path; what the dialog must
  show about the work; how it is dismissed or skipped; and how it behaves for
  keyboard-only use.

### Modified Capabilities

- `conflict-policy`: a collision decision MAY carry a caller-supplied
  destination name, and that name is subject to the same write-time collision
  re-check as any other destination. Non-conflict failures become answerable by
  a parked-job decision rather than only by the submit-time `ErrorPolicy`, which
  gains an `Ask` member. Retry semantics are defined so that retrying an item
  cannot double-apply a partially completed effect.
- `frontend-api`: additive command and type changes carrying the supplied name,
  the failure decision, and the destination validation query the dialog needs.
- `queue-ui`: the parked-job surfaces (conflict card, details dialog Issues tab,
  drawer attention row) gain the supplied-name and failure-decision routes, and
  present both sides of a collision.

## Impact

- **Specs**: new `transfer-request`; deltas to `conflict-policy`,
  `frontend-api`, `queue-ui`.
- **Rust**: `helm-ops` (decision plumbing, retry semantics, failure parking),
  `helm-api` (types + schema snapshot), `helm-core` (dispatch, destination
  validation).
- **Frontend**: a new overlay in `apps/helm-desktop/frontend/src/overlays/`
  reusing the existing `shell-overlay` dialog system; the F5/F6 invocation route
  through `keys/resolver.ts`, `coreCommandGateway.ts` and core registered
  `file.copy` / `file.move` handlers in `workspace/commands.rs`; `ConflictCard.tsx`;
  `TransferDetails.tsx`'s Issues tab.
- **Consumers**: `apps/helm-cli` and `apps/helm-tui` consume the shared command
  union and match `ErrorPolicy` exhaustively; update them together. The CLI
  needs a non-interactive way to express the new decisions.
- **Keymap**: F5/F6 keep their bindings; the dialog adds no new global chord.
  A modifier or setting to bypass the dialog is outside this change.
- **Shipped predecessors**: `workspace-operations-redesign` was archived on
  2026-09-09, favorites on 2026-10-07 and TUI on 2026-10-11. Extend their existing
  band, drawer, details dialog and frontend consumers; there is no pending
  predecessor implementation to wait for.

## Decision record

This change is recorded as [ADR-0122](../../../../docs/adr/0122-parked-answers-require-durable-identity-and-retry-proof.md), covering durable parked answers and positive retry proof, and [ADR-0123](../../../../docs/adr/0123-core-owns-confirmed-transfer-intents.md), covering core-owned captured transfer confirmation.
