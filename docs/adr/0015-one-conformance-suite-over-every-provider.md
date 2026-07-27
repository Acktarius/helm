# 0015. One conformance suite over every provider; platform differences are declared, not omitted

- **Status**: Accepted
- **Date**: 2026-07-27
- **Area**: helm-testkit / provider verification
- **Related**: openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/, ADR-0012, ADR-0013

## Context

`FakeVfs` is the default harness for logic (`AGENTS.md`); `LocalProvider` is what ships. If the two
implement one write-side semantic differently, the engine built on top passes every fast in-memory
test and corrupts real files — a defect that survives longest precisely because the quick tests stay
green. Per-provider test sets cannot catch it: each provider is then verified against its own
behaviour.

Some behaviour genuinely does differ by platform — case-insensitivity, reserved device names, path
length. Omitting those cases where they do not apply produces a suite that reads as covering them.

## Decision

Verify the write-side contract with **one suite, parameterised over a provider factory**, run
against every implementation. A new provider is registered rather than given its own tests.

Platform differences are **declared** through an `Expectations` descriptor (case sensitivity,
rename-over-existing, reserved names, path-length limit) that selects *which assertion a case
makes*, never whether it runs. A declaration is a promise the suite holds the provider to from both
sides: a provider whose behaviour contradicts what it declared fails, and a provider declaring a
non-conformant position fails a separate case. Capability flags are checked in both directions —
every `true` flag must succeed on valid input, every `false` flag must refuse with `Unsupported`
having changed nothing.

The suite's own discriminating power is proved by **committed tests**, not by review: a dozen
deliberately-divergent providers, each breaking exactly one covered semantic, with the failing case
set and each case's failure reason pinned.

## Alternatives considered

- **Per-provider test sets** — rejected: they verify each provider against itself, which is the
  divergence this exists to catch.
- **Skip inapplicable cases per platform** — rejected: a silently-omitted case reads as a passing
  one. The suite reports every skip with a reason, and both callers assert the skip set exactly.
- **Prove discrimination by mutating a provider once, by hand** — rejected: a one-off check does not
  survive the next change. The divergent providers are permanent fixtures.
- **Chosen — one suite, declared expectations, discrimination proved by committed tests.**

## Consequences

### Positive
- A semantic divergence between the in-memory and real providers fails CI on all three OSes, which
  is where case-insensitivity and reserved names actually differ.
- Registering `LocalProvider` cost one file, and its first run passed — then six deliberate
  mutations to the provider confirmed that was not luck.

### Negative
- The suite is only as good as its cases, and it can be blind in provider-specific ways it cannot
  see — ADR-0014 records one such hole and the test that covers it. A green suite is evidence, not
  proof.
- "A mid-write I/O error leaves the original intact" cannot be covered uniformly: nothing portable
  makes a real write fail partway. `FakeVfs`'s fault scheduler covers it in-process, and a
  `dev-fixtures`-gated CLI hook covers it from a shell.

### Neutral
- The suite lives in `helm-testkit`, so `helm-vfs`'s own tests drive `LocalProvider` through it —
  and `helm-testkit` consequently graduated to a gated coverage floor, since a harness with
  untested corners cannot be evidence for anything.

## References

- Archive: `openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/`
- Specs: `openspec/specs/vfs-write/spec.md` (§ "One conformance suite covers every implementation")
- Suite and its discrimination proof: `crates/helm-testkit/src/conformance/`,
  `crates/helm-testkit/tests/conformance.rs`
