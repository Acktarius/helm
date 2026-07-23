# 0003. Fake provider behind `dev-fixtures`; permanent stack wiring

- **Status**: Accepted
- **Date**: 2026-07-23
- **Area**: helm-cli / helm-testkit / VFS
- **Related**: openspec/changes/archive/2026-07-23-phase-0-bedrock/, ADR-0001

## Context

Phase 0 needs a working `ls` without a real local disk provider (Phase 1). Linking the test harness into the forever-default CLI binary would pollute release builds later.

## Decision

Wire `helm-cli → helm-api → helm-core → VfsProvider` permanently. Supply Phase 0 listings via `FakeVfs` only behind the Cargo feature **`dev-fixtures`** (default in Phase 0; drop from defaults when the local provider lands). Unsupported VFS ops return typed `VfsError::Unsupported` — never panic — with workspace Clippy denying `unwrap_used` / `expect_used` / `panic` on core crates.

## Alternatives considered

- **Hard-code FakeVfs into release CLI** — rejected: couples shipping binary to testkit
- **Skip CLI until local provider** — rejected: no e2e spine proof
- **Chosen — feature-gated fake + permanent wiring** — honest tracer bullet

## Consequences

### Positive
- Release path can shed testkit without rewriting the stack
- No-panic policy is mechanical from day one

### Negative
- Phase 0 default feature set differs from post–Phase 1 defaults (documented)

### Neutral
- One fault-injection hook ships now; full fault matrix is a follow-on

## References

- Archive: `openspec/changes/archive/2026-07-23-phase-0-bedrock/`
- Specs: `openspec/specs/fake-vfs-harness/`, `openspec/specs/vfs-provider/`, `openspec/specs/helm-cli-ls/`
