## Context

Every listing Helm opens uses `ListingDeadlinePolicy::default()`. `open_session`
(`crates/helm-core/src/workspace/mod.rs:136`) is the single funnel for tab
creation, navigation, and session restore, and it calls
`ListingSession::open_with_watch`, which hard-codes the default policy. No
production call site passes anything else.

That default fails a session if no batch has landed within 200 ms
(`session.rs:1494`). GVfs SMB shares enumerate through the local provider across
a FUSE mount, so their first `readdir` crosses the network — reliably longer than
200 ms on a cold share.

Two structural facts shape the design:

1. **An OS-mounted network share is `Local` to the VFS.** Provider kind alone
   cannot tell a CIFS/GVfs share from a local directory. Something else has to
   carry that knowledge.
2. **A wedged provider cannot be timed out.** The pump thread
   (`session.rs:1339`) blocks inside `provider.list()` / `stream.next()`. The
   batch loop exiting only drops the receiver, which the pump observes at its
   next `send` — which a wedged provider never reaches. Any deadline that claims
   to free a stuck worker is not doing so.

## Goals / Non-Goals

**Goals:**

- A healthy network share lists successfully however long its first entry takes.
- Slowness is visible within 500 ms and never misreported as failure.
- The user can stop waiting on their own terms and retry.
- Classification adds no filesystem probing and no new cached state.

**Non-Goals:**

- Network Location naming, breadcrumb rooting, junk-drive filtering, discovery
  deduplication, and auto-reconnect status noise. These are a separate change.
- Changing the find engine's deadline behaviour. Find shares the policy type but
  has its own no-progress semantics; this change preserves them exactly.
- Covering the blocking `provider.metadata()` probe that runs before a session
  opens (`workspace/mod.rs:159`). Real gap, different fix, tracked as a finding.
- Any key binding for cancel.

## Decisions

### D1 — Classify by cached Location prefix, not by provider kind

A path gets the network budget when the resolved provider kind is remote, **or**
when the longest-prefix cached `Location` covering it has kind `Network` or
`Remote`.

The second clause is the one that matters: it is the only signal available that
distinguishes an OS-mounted share from a local directory. `provider_identity`
already performs exactly this match to produce the pane chrome's provider label
(`workspace/chrome.rs:60`), so this reuses a proven lookup over data the
workspace already caches.

*Alternatives considered.* Re-reading `/proc/mounts` per session open — correct
but adds I/O to every navigation, and the drive cache exists precisely to avoid
that. Tagging the mount table at mount time — cleaner in principle, but the
mount table is keyed by provider, not by Location, and OS mounts are discovered
by the drive probe rather than being mounted by Helm at all.

*Consequence.* `open_session` and `open_resolved_session` grow a `&[Location]`
parameter, threaded through 8 call sites. `Workspace::new_with_clock` runs
before a drive snapshot exists and passes an empty slice, which resolves to the
local budget — correct for startup, which opens local roots.

### D2 — Thresholds mark states; they never fail a listing

`first_batch_by` is removed. `slow_after` becomes the indicator threshold
(500 ms), a new `stall_after` becomes the escalation threshold (1 s local, 5 s
network), and neither ends the session. Only a provider error does.

*Why not simply raise the numbers?* Any fixed number is a guess that some share
will exceed, and exceeding it destroys a listing that was about to succeed. The
failure mode is silent data loss dressed as an error message. Marking states
instead is strictly more informative and cannot be wrong.

*Why two thresholds rather than one?* Showing Cancel at 500 ms would make it
flicker on local directories that settle at 600 ms. The indicator is cheap to
show early; a control asking the user to make a decision is not.

### D3 — Drop `hard_deadline` from listing; keep it for find

The 30 s post-first-batch abort is removed from `batch_loop`. Per the threading
analysis above it never freed a wedged worker; its only observable effect was
truncating large healthy listings over slow links and marking them `Failed`.

The field stays on the policy type because `find/engine.rs:603` uses it for a
genuinely different rule — time since last *progress*, not time since start.
Find will construct its policy with the previous 50 ms slow threshold explicitly
so its badge timing does not drift with the listing default. Keeping find
byte-identical keeps its specs and scenarios out of this change.

*Alternative considered.* Splitting find onto its own policy type is tidier and
probably right eventually, but it widens the diff into find's test surface for
no benefit to this change's goals.

### D4 — Two new phases rather than reusing `Failed`

`EnumerationPhase` gains `Stalled` and `Cancelled`.

Folding `Stalled` into `Failed` would put a wait behind the error alert.
Folding `Cancelled` into `Failed` would report the user's own action as a fault
— and `panelState` checks `listing_error` first, so both would render as errors.
Distinguishing them on the wire is what lets every frontend tell "still working",
"you stopped this", and "this broke" apart.

*Cost, accepted.* The enum is wire-visible, so every exhaustive consumer needs an
arm: `helm-api` (enum + schema snapshot), `helm-core` (`session`, `listing`,
`dispatch`), `apps/helm-tui/src/search.rs:179`, `apps/helm-cli`, and the
regenerated TypeScript. Find never produces the new variants, so its TUI arms
are unreachable-by-construction and map to existing copy.

### D5 — Cancel is a mutation variant, not a registry command

`Command::CancelListing { }` follows the `SetFilter` precedent: addressed to a
tab, dispatched through the existing mutation path. An `Execute { id }` would
require a command registry entry and regenerate the keymap snapshot, which the
"pane control only" decision explicitly rules out.

`ListingSession::cancel_enumeration()` sets the existing `shared.cancel` flag
(today only set by `Drop`, `session.rs:1319`), sets the `Cancelled` phase, and
emits. It is a no-op on an already-terminal session, so a cancel racing a
completing enumeration cannot rewrite the outcome.

### D6 — Loading lives in the pane; cancellation keeps context

The progress strip below the status line is replaced by a small centred loading
state inside the file-list viewport. It is present for every unfinished phase,
including the initial request, and remains until the listing reaches a terminal
phase. Landed rows are retained beneath it, so the indicator neither makes the
pane look empty nor blocks streaming results.

Cancellation does not navigate automatically. The cancelled pane keeps its
path and any rows already received, then offers Retry and Back. Back dispatches
the existing addressed `nav.history_back`; it returns to the previous directory
when history exists and is a safe no-op for a tab launched directly at the
stalled directory. This preserves context while giving the user an immediate
escape route.

*Superseded presentation.* The earlier plan placed a wide indeterminate strip
in pane chrome and delayed it until Slow. Real rendering showed that the shared
row-layout progress style could consume much of a column pane and leave the
file viewport looking empty. The user's follow-up explicitly replaced that
choice with the centred, quiet presentation above.

## Risks / Trade-offs

- **A genuinely dead host now waits forever instead of erroring** → This is the
  intended trade and the reason Cancel is mandatory rather than optional. The
  pane says "taking longer than usual" and offers a way out, which is honest;
  the old behaviour claimed a timeout it had not actually established.
- **Widening a wire enum touches five consumers** → All are in-repo and listed
  in the proposal's Impact. The compiler finds every exhaustive match; the
  schema snapshot test finds the wire surface.
- **Threading `&[Location]` through 8 call sites is mechanical churn** → Kept to
  one parameter on two private functions. The alternative (per-open I/O) costs
  more permanently.
- **Find shares the policy type it no longer fully uses** → Accepted for now:
  the field is documented as find-owned, and D3 records why splitting the type
  was deferred.
- **Cancel racing completion** → Handled by making cancel a no-op on terminal
  sessions, with a spec scenario pinning it.

## Migration Plan

No data migration; no persisted format changes. The change is a coordinated
in-repo update: widen the wire enum and add the command, update core, then
update the three frontends in the same change so nothing compiles against a
half-widened contract. Rollback is a straight revert — nothing outside the repo
consumes the schema.

## Open Questions

None. The escalation thresholds (1 s local, 5 s network), the never-fail-on-slow
rule, the indicator style, and cancel's UI surface were all settled with the user
before planning; see the session's `brainstorm/decisions.md`.
