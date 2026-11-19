# 0147. Observe operation arrivals off the listing path

- **Status**: Accepted
- **Date**: 2026-11-19
- **Area**: VFS / operation engine / listing reconciliation
- **Related**: openspec/changes/archive/2026-11-19-cursor-keyboard-and-selection-flow/, ADR-0054, ADR-0143, ADR-0144

## Context

Windows fast listing metadata omits file IDs. A destination basename alone cannot
prove that a renamed or created object survived there. Opening an identity handle
for every row would add unwanted work to large-directory reads and copies.

## Decision

Offer optional operation-scoped identity observations on VFS providers. Native
Windows observations use a no-follow attribute handle and volume/file/birth
identity. Explicit rename observes before mutation; explicit mkdir observes its
created result. Retain at most 16 runtime observations per job, separate from
undo effects, authorization, receipts and journals.

Enrich only a requested arrival slot on an off-lock worker, with at most 16
retained probe slots per listing. Bind the result only if enumeration epoch,
insert stamp and generation still match. Require operation proof, object identity
and unchanged user context before landing the cursor. Unsupported identity fails
closed. Ordinary listing/copy/bulk move does no identity open per file.

## Alternatives considered

- Enrich all listing rows: rejected because the storage work scales with directory size.
- Follow a matching name: rejected because a replacement can occupy that name.
- Reuse undo authorization as cursor evidence: rejected because observation does not require reversible mutation support.

## Consequences

### Positive

- Native rename/new-folder continuity works without slowing ordinary large listings.
- Replacement and newer-input guards remain in force.

### Negative

- Providers without identity support cannot promise a verified arrival landing.

### Neutral

- Observations are not recovered after restart and do not enable Windows Undo.

## References

- [Archived change](../../openspec/changes/archive/2026-11-19-cursor-keyboard-and-selection-flow/proposal.md)
- [Native and headless evidence](../reports/ux-audit-2026-11-18-phase4/README.md)
