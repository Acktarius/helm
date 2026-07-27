# 0014. `LocalProvider` stages beside the destination and hides staging from its own surface

- **Status**: Accepted
- **Date**: 2026-07-27
- **Area**: helm-vfs / local provider
- **Related**: openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/, ADR-0012, ADR-0015

## Context

ADR-0012 requires that no temporary a provider uses be "enumerable at a name a caller could see in
a listing". On a real filesystem those two requirements pull against each other: a rename is atomic
only within one filesystem, so the temporary must live in the destination's own directory — where
it is an ordinary directory entry that `list` would show.

Buffering the file in memory satisfies the letter of the rule and is not an option; a file manager
copies files larger than RAM. `O_TMPFILE` plus `linkat` gives a genuinely invisible temporary and
exists only on Linux.

## Decision

Stage into a file **beside the destination**, named with the reserved prefix `.helm-staging.`, and
make `LocalProvider` refuse to surface that name at all: `list` omits it, and `resolve` rejects it
so `metadata`, `read`, `write`, `delete` and `rename` all answer `NotFound`. The file exists on
disk; it is not on this VFS's surface, which is what the contract actually asks for.

Refusing it everywhere rather than only in `list` is deliberate — "hidden from `list` but visible
to `metadata`" is the half-measure ADR-0012 explicitly rules out.

## Alternatives considered

- **A visible temporary, cleaned up afterwards** — rejected: it violates ADR-0012 as written, and
  the conformance suite asserts the exact listing during an in-flight write.
- **Buffer the whole file, write and rename inside `finish`** — rejected: bounded by RAM, which a
  file manager cannot be.
- **`O_TMPFILE` + `linkat`** — rejected: Linux-only, so macOS and Windows would need the fallback
  anyway and would be the platforms running the less-tested path.
- **Weaken ADR-0012 to "not left behind" instead of "not enumerable"** — rejected: the requirement
  turned out to be implementable, and weakening a contract to fit the first hard implementation is
  how guarantees quietly become aspirations.
- **Chosen — a real staging file the provider declines to show.**

## Consequences

### Positive
- Works for any file size, on all three platforms, with one code path.
- Matches what a user wants: nobody needs to watch half a copied file appear beside the real one.
- The prefix is part of the contract rather than an implementation detail, so a name collision is
  documented rather than surprising.

### Negative
- **A staging file orphaned by a dead *process* is invisible to Helm and removable only from
  outside it.** A dead *handle* is fine — `abandon` and `WriteHandle`'s `Drop` both clean up — but
  nothing survives a `SIGKILL` to do the cleaning. Reaping those belongs with the persisted
  operation queue in Phase 3A-ii, which is the component that will know a write was ever in flight.
- A user file genuinely named `.helm-staging.*` becomes unreachable through Helm.
- It makes the shared conformance suite **structurally blind** to a leaked temporary for this
  provider: the suite inspects a listing, and the listing is what does the hiding. Demonstrated,
  not assumed — making `abandon` leak its staging file left the entire suite green. The gap is
  covered by `tests/local_write_atomicity.rs`, which reads the directory with `std::fs` underneath
  the abstraction, and that is the only vantage point from which a hidden leak is visible.

### Neutral
- `list` filters after the stat fan-out, reading the `VfsName` the mapper already built, so the
  filter costs no extra allocation on the 100k-entry path. The P1 enumerate budget was unmoved
  (76 ms against 150 ms).

## References

- Archive: `openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/`
- Specs: `openspec/specs/local-provider/spec.md`, `openspec/specs/vfs-write/spec.md`
- Implementation and its stated limits: `crates/helm-vfs/src/local_write.rs`
