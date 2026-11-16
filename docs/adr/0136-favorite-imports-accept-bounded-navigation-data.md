# 0136. Favorite imports accept bounded navigation data

- **Status**: Accepted
- **Date**: 2026-11-16
- **Area**: Favorites interchange, core and platform
- **Related**: [F9 archive](../../openspec/changes/archive/2026-11-16-favorites-import-export/proposal.md), [ADR-0119](0119-favorites-use-stable-typed-identity-and-serialized-v2-transactions.md), [ADR-0126](0126-favorites-store-writes-the-lowest-schema-version-its-contents-need.md), [ADR-0132](0132-dynamic-favorites-are-explicit-templates.md), [ADR-0133](0133-dynamic-targets-resolve-only-on-open-or-preview.md)

## Context

Foreign hotlists mix destinations with executable commands, application variables
and references to other files. Migration must preserve existing favorites and
remain safe to preview without opening targets or connecting to servers. The
same rules must serve the headless CLI, desktop and TUI.

## Decision

Treat imports as bounded, untrusted navigation data owned by core. Parse and
classify outside the workspace critical lock with explicit input and observation
bounds. Never execute menu actions, expand a shell, follow redirects or includes,
resolve XML entities, probe imported targets or create connections. Match remote
descriptors against existing saved connections; keep unsupported and ambiguous
entries visible. Bind selection to preview and store revisions, then apply as
one append-only transaction through ADR-0119 with one revision-checked batch
Undo. Preserve existing records and ordering, and ADR-0126's minimum store version.

Save explicit import-only variable overrides as fixed fragments so they survive
restart. Other supported references retain ADR-0132/0133 dynamic semantics.
Source-specific syntax must not reinterpret URI escapes as native variables.
Platform enumeration belongs behind bounded probes; frontends consume typed
observations rather than parsing foreign configuration themselves.

## Alternatives considered

- **Execute foreign menu actions**: rejected because migration would become an
  execution boundary with unrelated side effects.
- **Validate targets or create connections automatically**: rejected because
  preview would acquire filesystem/network side effects.
- **Merge or append one record at a time**: rejected because it rewrites existing
  intent or permits partial imports and multiple revisions/Undo steps.
- **Parse in each frontend**: rejected because rules would diverge and break P2.

## Consequences

### Positive

- Preview is reviewable, cancellable and independent of target availability.
- Failed transactions preserve the previous document and Undo state.
- Every frontend shares the same trust boundary and durable behavior.

### Negative

- Unsupported actions and ambiguous connections require user decisions.
- Classification and whole-store validation have measurable work costs; advisory
  timing misses remain visible in the implementation evidence.

### Neutral

- Exact syntax, bounds and platform coverage remain in the capability contracts.

## References

- [Archived design](../../openspec/changes/archive/2026-11-16-favorites-import-export/design.md)
- [Interchange contract](../../openspec/specs/favorites-interchange/spec.md)
- [Atomic import contract](../../openspec/specs/hotlist-store/spec.md)
- [Verification and limits](../../design/workspace-refresh/evidence/favorites-import-export/README.md)
