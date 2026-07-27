# 0012. Atomic publish is a provider obligation, never an engine recipe

- **Status**: Accepted
- **Date**: 2026-07-27
- **Area**: helm-vfs / provider contract
- **Related**: openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/, ADR-0005, ADR-0013, ADR-0014

## Context

`ARCHITECTURE.md` §8.5 requires that a cancelled or failed operation leave no orphaned partial
state. Someone has to implement that, and the write path had two candidates: the operation engine
(one recipe, written once) or each provider (one guarantee, honoured differently).

The recipe is not portable. A rename is atomic only within a filesystem, so a same-filesystem
temporary is required — and only the provider knows where its destination actually lives. An
archive provider rewrites a central directory; a remote provider may use a server-side rename.
An engine that knew the trick for local disks would be wrong for both.

## Decision

State atomic publish as a **normative obligation on `VfsProvider`**, and let each provider choose
its mechanism. For the life of a `WriteHandle` and until `finish` returns `Ok`:

- no operation — `list`, `metadata`, `read` — may reveal the destination or partial content at it;
  "hidden from `list` but visible to `metadata`" does not satisfy this;
- if the destination already existed it keeps its **previous content, in full**;
- no temporary the provider uses may be enumerable at a name a caller could see.

A provider that genuinely cannot promise this reports `Capabilities::atomic_publish: false` so
callers degrade visibly, rather than quietly publishing a partial file at its final name. The
engine receives a *guarantee*, never a procedure.

## Alternatives considered

- **Engine-orchestrated write-to-temp-then-rename** — rejected: the engine cannot know which
  directory shares a filesystem with the destination, and the recipe is meaningless for archive and
  remote providers.
- **Assume atomicity universally, document it as an expectation** — rejected: the failure mode is a
  truncated file wearing the name of a good one, which is exactly the class this phase exists to
  prevent, and an expectation nobody verifies is not a guarantee.
- **Chosen — an obligation on the trait, a capability flag for those who cannot meet it, and one
  conformance suite (ADR-0015) that holds every provider to it.**

## Consequences

### Positive
- Every present and future provider inherits the guarantee by implementing the trait, rather than
  by remembering a recipe.
- Because the flag is an obligation rather than a hint, "this provider cannot do this" stays
  distinguishable from "this attempt failed" — the difference between offering to retry elsewhere
  and giving up.

### Negative
- Each new provider re-implements the mechanism, and each can get it wrong independently. The
  mitigation is the shared conformance suite, not review attention.
- The strictest clause — no temporary enumerable at a visible name — turned out to be the hardest
  to satisfy on a real disk, and forced the design in ADR-0014.

### Neutral
- `WriteOptions` stays empty. Appending and in-place mutation are incompatible with staging and
  publishing under the final name, so neither is silently the default; when a caller genuinely needs
  in-place semantics it arrives as an explicit opt-in that providers can refuse.

## References

- Archive: `openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/`
- Specs: `openspec/specs/vfs-write/spec.md`, `openspec/specs/vfs-provider/spec.md`
- Contract text: `crates/helm-vfs/src/provider.rs` (the `VfsProvider` atomic-publish section)
