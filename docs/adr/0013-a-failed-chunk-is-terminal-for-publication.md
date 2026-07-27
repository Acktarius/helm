# 0013. A failed chunk is terminal for publication, enforced at the handle

- **Status**: Accepted
- **Date**: 2026-07-27
- **Area**: helm-vfs / write handles
- **Related**: openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/, ADR-0012

## Context

A write chunk fails partway — `ENOSPC` five bytes into replacing a 61-byte file — and the caller
calls `finish()` anyway. The provider published the five bytes, destroying the original.

The contract said both things at once. Its atomic-publish section promised that "a failed or
abandoned overwrite is not allowed to truncate" the destination, *and* scoped that promise to
"until `finish` returns `Ok`". Under the first reading the behaviour was a defect; under the second
it was the caller's prerogative. Nobody had decided, and the `vfs-write` capability's own scenario
— "a failed write leaves the previous content intact… not a truncated or mixed result" — was
therefore unenforced.

## Decision

**Any error from `WriteHandle::write` poisons the handle.** `finish()` afterwards refuses without
consulting the sink, and abandons on the way out so no staging state leaks. There is no flag, and
no way for a caller to insist.

Enforce it in **`WriteHandle`**, not in each `WriteSink`. Every caller goes through that wrapper, so
a new provider inherits the guarantee instead of having to remember it, and no sink can publish a
half-written file behind its back. A sink that miscounts its accepted bytes poisons the handle for
the same reason: it has told us nothing usable about how much of the buffer landed.

## Alternatives considered

- **Publishing after a failure stays the caller's explicit choice**, with the contract sharpened to
  say so — rejected: there is no case in a file manager where publishing a prefix is what the user
  wants, and a naive engine loop that ignores the write error would truncate a user's file. The
  decision would trade a real safety property for a use case nobody has.
- **Refuse `finish` only when the destination already exists** — rejected: semantics that depend on
  medium state mean the same code path behaves differently run to run, and every caller has to
  reason about which case it is in.
- **Chosen — terminal for publication, enforced once at the wrapper.**

## Consequences

### Positive
- The `vfs-write` scenario is satisfied unconditionally, for every provider, present and future.
- A whole class of engine bug disappears by construction: ignore the error, finish anyway.
- The guarantee is pinned by a test driving a deliberately *willing* sink — one whose own `finish`
  would happily publish four bytes — which is what makes it a contract rather than one provider's
  behaviour.

### Negative
- A caller that legitimately wants the bytes that landed (a resumable download, say) must write them
  to a path it names itself. That is more work, and it is the right place for the decision.
- It reverses an earlier position in the same change, which had made "a failure leaves the handle
  publishable" an explicitly tested property. Three tests had to be rewritten.

### Neutral
- The crash-versus-failure distinction survives, relocated to where it is still observable: a crash
  discards the staged content at the failing chunk, while a failure leaves it inspectable until the
  caller drops or finishes the handle. Neither can publish. `FakeVfs::inspect` is how tests observe
  "exactly N bytes landed" without anyone being allowed to publish them.

## References

- Archive: `openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/`
- Specs: `openspec/specs/vfs-write/spec.md`
- Contract text and the wrapper-level test: `crates/helm-vfs/src/provider.rs`
