# Findings — building the first graphical frontend against `helm-api`

`design.md` says a gap found while building this shell "is the change's most
valuable possible outcome and must not be smoothed over". This file is where
those go, as they are found, so task 10.4 formalises a record rather than
reconstructing one from memory.

Each finding states what the API says, what it does, what the frontend had to
do about it, and what would fix it.

---

## FINDING-1 — a directory's `size` is undecidable on the wire

**Status**: open · **Found in**: task group 3 (the file panel) · **Severity**: medium

**What the contract says.** `helm_api::Row::size` documents, for a directory:
`0` until a recursive size has been explicitly computed via
`select.toggle_size`, and the last computed value after that — "there is no
third state distinguishing 'never computed' from 'computed and genuinely
empty'; both read as `0`."

**What actually happens.** `LocalProvider` passes the provider's raw metadata
through, so an uncomputed directory arrives with its **inode** size — 4096 on
ext4, not 0. Verified directly: `stat -c %s crates/helm-core/src/command` →
`4096`, and the panel rendered "4.0 KB" beside every folder.

**Why it matters.** The two states the contract says are indistinguishable
(`0` = never computed, `0` = computed and empty) are not the states that
actually occur. The real ambiguity is worse: a frontend receives a number and
cannot tell whether it is a **computed recursive size** or an **inode size**,
and those differ by orders of magnitude. In a file manager that number is what
a user reads to decide what to copy, so rendering the wrong one is not a
cosmetic error.

**What the frontend did.** Renders "—" for every directory and ignores `size`
entirely (`FilePanel.formatSize`). Deliberately *not* worked around by
guessing — treating 4096 as "probably an inode" would be the frontend
inventing a semantic the API declined to provide, and it would be wrong for
any directory whose computed size happens to be 4096.

**What would fix it.** The wire needs to say which it is. Either:

- carry the computed size in a distinct, optional field (`computed_size:
  Option<u64>`), leaving `size` as the provider's raw value; or
- have the provider normalise an uncomputed directory to `0` so the documented
  contract becomes true, accepting that a genuinely-4096-byte computed size is
  then indistinguishable from uncomputed.

The first is better: it keeps the raw value available and makes "computed"
explicit rather than inferred. Either way, `select.toggle_size` is Phase 2B-ii
or later, so this is not urgent — but it must be settled **before** a
directory size is ever displayed as a number, or the first display will be
wrong.

---

## RESOLVED-1 — per-keystroke chord resolution is affordable

**Status**: resolved · **Answered in**: task group 5 (keymap wiring)

**The question** (`design.md`, Open Questions): decision 2 says the frontend
resolves every chord through core rather than caching the keymap. Is that
affordable on a render loop's critical path, or does the frontend need a
locally-cached binding table?

**Measured**: **1.303 µs per keystroke** — core-side resolution through
`ShellState`, the same path the bridge takes, over 10,000 iterations after a
warm-up, in an **unoptimised debug build**
(`tests/chord_resolution_cost.rs`).

A frame at 60 fps is 16,670 µs. Resolution is roughly **0.008%** of one
frame, in the slowest build configuration that exists. Caching a keymap in
the frontend would be a premature optimisation by four orders of magnitude,
and it would cost the thing decision 2 is protecting: a second frontend that
is a data file rather than a rewrite.

**Not yet measured**: the IPC half. A keystroke in the real shell also pays
one round trip across the Tauri boundary, which is R2's budget (< 5 ms) and
is measured by the acceptance run in task group 8 with a real webview in the
loop. If a keystroke ever *feels* slow, that is where the cost will be — and
the remedy is still at the boundary, not a keymap in the frontend.

The test reports rather than asserts a timing (`AGENTS.md`: assert work, not
wall-clock). Its one assertion is the non-flaky one: a single keystroke must
not approach a whole frame. If that ever fires, this question genuinely needs
reopening.

---

## FINDING-2 — events are unreachable without owning the `Workspace` exclusively

**Status**: open · **Found in**: task group 6 (events and invalidation) · **Severity**: medium

**What the API offers.** `Workspace::events()` returns
`&std::sync::mpsc::Receiver<TaggedEvent>`. `Receiver` is `Send` but **not
`Sync`** and not cloneable, and the reference borrows the workspace.

**Why that is a problem for a graphical frontend.** A GUI needs two things at
once: the workspace **shared** (commands and queries arrive from the UI on
demand) and the event stream **pumped continuously** (so a directory changing
underneath refreshes the panel). The current API can supply either alone but
not both:

- to block on `recv()` you must hold a borrow of the workspace for the
  lifetime of the wait, which means no command or query can run meanwhile;
- to share the workspace behind a lock you can never obtain a receiver that
  outlives one lock acquisition.

`helm-cli watch` does not hit this because it *owns* the workspace on one
thread and does nothing else while watching — the shape a CLI can afford and
a UI cannot.

**What the shell did.** A pump thread that wakes on a short interval, takes
the lock, drains with `try_recv()`, releases, and emits. Confined to
`ShellState::drain_events` and marked. It works, and it is **polling** — the
one shape `ARCHITECTURE.md` avoids elsewhere, where events are pushed and
queries never block.

**Why it matters beyond this shell.** The remote-core topology (ADR-0004) has
the same requirement in a sharper form: a serve loop must pump events to a
socket while concurrently answering queries on the same workspace. Whatever
fixes this for the desktop shell is the same thing that topology will need,
so it is worth fixing once rather than working around twice.

**What would fix it.** Any of:

- have `EventBus` hand out a cloneable, `Sync` subscription (a crossbeam
  channel, or an `Arc<Mutex<Receiver>>` owned by the bus rather than borrowed
  from the workspace);
- expose `Workspace::subscribe() -> EventSubscription` that owns its own
  receiver half and can be moved to another thread;
- or a callback registration, though that is the least transport-neutral of
  the three and would sit awkwardly with ADR-0004.

The second reads best against the existing design: it keeps the bus's
ownership where it is and gives a frontend something it can move.

---

## FINDING-3 — the Rust test suite cannot see the webview half

**Status**: mitigated · **Found in**: task group 6 (events) · **Severity**: high (process, not code)

**What happened.** Live invalidation did not work: a file created under a
running window never appeared in the panel. Meanwhile **every test passed** —
the pump drained core's events correctly, `to_api_event` mapped them
correctly, and four integration tests asserted exactly that.

The cause was a missing Tauri **capability**. Tauri 2 gates `event.listen`
behind its ACL, `apps/helm-desktop/capabilities/` did not exist, so nothing
was granted: the shell emitted, and the webview was never permitted to hear.
Instrumenting the pump showed it emitting
`ListingUpdated { tab: 0, generation: 3, total: 3 }` into a void.

**Why it matters more than the bug.** The bug was one file. What it revealed
is a **class of defect the Rust suite is structurally blind to**: anything
that goes wrong *between* the Rust boundary and the rendered pixels —
capabilities, IPC permissions, asset loading, a frontend listener that never
registered. This is the second one this change has hit; the first was the
`devUrl` misconfiguration in group 2, where the window rendered "Could not
connect to localhost" while every test was green.

Both were found the same way: by running the app and **looking at it**.

**Mitigation applied.** A structural test asserts the capability file exists,
grants a `core:event` permission, and targets the `main` window — the nearest
a fast test can get to the defect. It would have caught this exact
regression; it would not catch the next member of the class.

**The real fix is task group 8.** The acceptance run drives the whole chain —
launch, render, query, measure — and is the only gate that can see the half
of this application the Rust suite cannot. It is worth treating as
load-bearing rather than as a nice-to-have, and worth extending to cover the
event path specifically.

---

## NOTE-1 — task 7.1's premise was wrong, in the safe direction

**Status**: noted · **Found in**: task group 7

Task 7.1 says to confirm write bindings "resolve in core but reach no
engine". They do not resolve at all: there are **no write commands in the
registry**, so `F5`, `F6`, `F7`, `F8`, `Shift+F4`, `Shift+F6`, `Delete` and
`Shift+Delete` all return `Unbound`.

That is the better state and worth stating rather than quietly satisfying the
task as written. An unbound key cannot be mistaken for a working one, and the
frontend deliberately does not `preventDefault` an unbound chord, so it
reaches the browser like any other unhandled key instead of vanishing into a
window that swallows everything.

`tests/no_write_path.rs` asserts the current reality and says, in the failure
message, what to do when Phase 3A-ii changes it: the assertion becomes
"bound and guarded" rather than being deleted.

**One thing to carry into 3A-ii**: `Shift+Del` is not a valid chord —
`helm_core::keymap::chord` names that key `Delete`, and `Shift+Del` is
rejected as an unrecognised key name. `ARCHITECTURE.md` §7.1 writes the
permanent-delete binding informally as `Shift+Del`, so whoever registers it
must spell it `Shift+Delete` in the keymap or the binding will fail to load.

---

## NOTE-2 — a race I shipped in group 4, caught in group 7

**Status**: fixed · **Found in**: task group 7 (running the full suite)

`a_navigation_command_moves_only_the_active_pane` failed once, on a full
workspace run, having passed every run since it was written in group 4:

```
assertion `left != right` failed: the active pane must have navigated
  left: "/tmp/.tmpmxSAT3"   right: "/tmp/.tmpmxSAT3"
```

**Cause.** Enumeration is asynchronous — `Workspace::new` returns before the
listing lands. `cursor.down` against a view that has not landed moves
nothing, so `nav.enter` has no directory to enter and the pane stays put.
Three tests had the same shape.

**Fix.** A bounded retry-poll on `WindowResult::complete` before any cursor
command, not a sleep: a fixed sleep either flakes on a loaded machine or
wastes time on a fast one (`AGENTS.md` — assert work, not wall-clock). The
deadline bounds a failure; a passing run leaves as soon as the listing is
complete. Verified with 15 consecutive clean runs.

**Worth recording** because the failure rate is the dangerous part. Eight
passes then a fail is the worst possible profile: frequent enough to be real,
rare enough that a green run reads as proof. This repo has removed
wall-clock-triggered flakes before (Phase 2A removed five), and the lesson
recurring here is that *asynchronous enumeration* is the specific hazard —
any new test that moves a cursor or enters a directory needs the same wait.

---

## RESOLVED-2 — R2 is satisfied: the windowed IPC roundtrip is ~1 ms

**Status**: resolved (with a caveat worth keeping) · **Answered in**: task group 8

**The risk.** R2 asks whether a windowed query can cross the Tauri IPC
boundary inside `ARCHITECTURE.md` §3's 5 ms budget, with real data.

**Measured**, over 60 idle queries of a 120-row window against a
20,000-entry directory, in a release build:

| | p50 | p95 |
| --- | --- | --- |
| roundtrip, main thread idle | **1 ms** | **1–2 ms** |
| roundtrip, during a scripted scroll | — | 7–17 ms |

**R2 is satisfied.** The transport itself is comfortably inside budget, and
the JSON serialisation ADR-0010 chose is not the cost some feared.

**The caveat, and how the first measurement was wrong.** The run initially
timed roundtrips *while* the scripted scroll was running and reported 27 ms
p95 — over budget, and the gate duly failed. That number was not IPC cost. It
was how long a promise waits behind `requestAnimationFrame` callbacks on a
saturated main thread, and it moved between 15 ms and 27 ms across runs
because contention is not a constant.

R2 is a budget on the *query*, so the query is now timed with the main thread
quiet, and the contended figure is reported separately and never gated. The
gap between them is the honest and interesting number: **while scrolling
hard, a query's answer can wait ~15 ms to be delivered even though the
transport took 1 ms.** That is a rendering-loop scheduling property, not a
transport one, and it is worth remembering when the operation engine starts
pushing progress updates into the same event loop.

**Caveat on the host.** Measured on a VMware guest with a software adapter.
Unlike frame timing, IPC roundtrip is not GPU-bound, so this figure travels
better than the frame numbers do — but it is still one machine, and
`docs/benchmarks.md` rule 0 applies to it as much as to anything else.

Frame timing on this host: p50 8–9 ms, p95 17 ms. **Not enforced and not
evidence** — R9 remains open (see `shell-acceptance`), and no measurement
from this machine can close it.
