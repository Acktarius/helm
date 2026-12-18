# 0210. Filter sync observations before windowing and keep approval independent

- **Status**: Accepted
- **Date**: 2026-12-18
- **Area**: Directory sync, core and frontend API
- **Related**: [ADR-0002](0002-bounded-api-list-window.md), [ADR-0153](0153-directory-sync-requires-a-reviewed-execution-plan.md)

## Context

The 125,000-entry default stopped otherwise readable comparisons. Filtering a single returned window also hid issues further down the tree. Users need to navigate the whole result without loading every row into a frontend or changing the operations under review.

## Decision

Let core scan without a default entry budget. Preserve explicit scan limits, cancellation, representational bounds and path safeguards. Index visible observations by result class during the ordered merge. Apply the display filter before slicing a bounded window. Keep the plan and its approval digest tied to the complete observations, comparison options and action overrides. A display filter never authorizes or excludes a file operation.

## Alternatives considered

- Raising the default moves the failure to a larger directory.
- Fetching every window to filter in the frontend makes the cost of showing one issue depend on its position and duplicates work across clients.
- A disk-backed comparison would bound memory further but would require storage, privacy and cleanup rules for file metadata.

## Consequences

### Positive

A jump to the last issue costs a bounded read. Frontends can show counts and navigate without holding the entire comparison.

### Negative

Rust memory still grows with observed paths, classification indices and review data. Operators can request a smaller scan explicitly.

### Neutral

Existing unfiltered wire requests still mean All. Rust callers supply a display filter when constructing the query. A partial comparison remains read-only.

## References

- [Archived design](../../openspec/changes/archive/2026-12-18-continuous-directory-sync/design.md)
- [Directory sync specification](../../openspec/specs/directory-sync/spec.md)
