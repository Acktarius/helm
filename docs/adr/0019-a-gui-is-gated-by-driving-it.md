# 0019. A GUI is gated by driving it; timing is enforced only where the host can answer

- **Status**: Accepted
- **Date**: 2026-07-27
- **Area**: apps/helm-desktop / CI, testing policy
- **Related**: openspec/changes/archive/2026-07-27-phase-2b-i-desktop-shell/, ADR-0008, ADR-0017

## Context

Twice during Phase 2B-i the application was visibly broken while **every test passed**:

- a `devUrl` in the Tauri config made debug builds load from a dev server that was not running, so
  the window rendered "Could not connect to localhost";
- no Tauri capability file existed, so `event.listen` was silently denied and the shell emitted
  invalidation events into a void.

In both cases the Rust suite was green, the process was alive, the window was mapped, and stderr
was clean. Both were found by running the app and looking at it.

That is a **class**, not two bugs: anything between the Rust boundary and the rendered pixels —
capabilities, IPC permissions, asset loading, a listener that never registered — is structurally
invisible to `cargo test`. A GUI verified only by unit tests is verified only on the side that was
never in doubt.

The second pressure is measurement. R9 asks whether WebKitGTK can hold 60 fps on Linux, and the
only hardware available — a virtual guest with a software adapter, and CI runners with no GPU —
cannot answer it. Asserting 60 fps there would be red on every run, and an always-red gate is
ignored within a week. Asserting nothing would let the risk quietly stop being tracked.

## Decision

Every graphical frontend ships with an **acceptance run**: the real binary, in autorun mode,
driving a scripted interaction with nobody at the keyboard, reporting one machine-readable line and
exiting non-zero on failure. It runs in CI, headless, on every push, and is a product-loop gate
like `helm-cli`'s e2e suite.

What it enforces is split by what the host can honestly answer:

| Check | Enforced |
| ----- | -------- |
| a window rendered, with a full window of rows | always |
| an invalidation event reached the frontend | always |
| windowed query roundtrip (R2) | always |
| frame budget (60 fps) | only where `HELM_UI_TRUST_TIMING=1` |

Frame times are **measured and reported everywhere, enforced nowhere by default**, following the
`HELM_BENCH_MULTIPLIER` precedent (ADR-0008). The `timing_enforced` flag travels **inside the
payload**, not beside it in prose: a frame number quoted later without its caveat is how "we
measured 60 fps" becomes folklore.

The scroll is **scripted, never manual**. A human produces a different velocity every run, and
comparing across machines is the entire point of measuring at all.

## Alternatives considered

- **A Playwright suite** — rejected for this slice: heavier, needs a browser driver in CI, and it
  still would not answer the frame-time question, which is what the risk is about. Not rejected
  forever; it belongs with the interaction surface 2B-ii adds.
- **Assert 60 fps everywhere** — rejected: red on every runner and on the development machine, and
  a gate that is always red is ignored.
- **Assert nothing about frames** — rejected: R9 stops being tracked the moment nothing measures it.
- **Trust manual verification** — rejected by evidence: manual verification is exactly what found
  both defects, and exactly what will not happen on someone else's Tuesday.

## Consequences

### Positive
- The invisible class is now gated. The run fails if nothing rendered, if the window was partly
  filled, if no event arrived, or if R2 is broken — and it caught a real R2 measurement error
  during its own construction.
- R2 was resolved as a side effect: roundtrip p50 1 ms / p95 1–2 ms against a 5 ms budget.
- A number cannot be quoted without its caveat, because the caveat is a field in the payload.

### Negative
- The shell must carry an autorun mode and a small instrumentation seam in production code.
  Collection is off unless the run enables it and the buffers are bounded rings, so an interactive
  window pays nothing — but the seam exists.
- The acceptance run writes one probe file into the directory under test, because a run that
  changes nothing cannot distinguish a working event path from a silently broken one. It is
  removed, and it happens only under autorun.
- The CI step is **unverified as written**: `xvfb-run` could not be installed on the development
  machine, so the run is proven against a real X display but never a virtual framebuffer — which is
  itself the R9 failure mode. Recorded in the step rather than discovered.

### Neutral
- The run is Linux-only in CI. R9 is a question about WebKitGTK; the other webviews would answer a
  different one, and neither runner offers a reliable headless GUI session. The app is still built
  and unit-tested on all three.

## References

- Archive: `openspec/changes/archive/2026-07-27-phase-2b-i-desktop-shell/`
- Specs: `openspec/specs/shell-acceptance/spec.md`
- The judge, with every failure branch unit-tested: `apps/helm-desktop/src/acceptance.rs`
