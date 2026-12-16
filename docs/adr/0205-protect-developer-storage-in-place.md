# 0205. Protect developer storage in place

- **Status** Accepted
- **Date** 2026-12-16
- **Area** Storage, operations, platform scheduling and all three frontends
- **Related** ADR-0164, ADR-0170, ADR-0180, ADR-0185

## Context

Builds can fill a drive between daily checks. Shell hooks only reach tools that inherit their configuration. Moving output into quarantine on the same volume leaves free space unchanged. Several agents can each see enough space for their next build even when the drive cannot fit them together.

## Decision

Monitor explicitly approved directories where tools already write. Keep monitoring, automatic permanent cleanup and tool routing as separate permissions. Measure free space and outstanding reservations by physical volume. Admit participating jobs under a short writer lock using a fresh measurement, even when a background check is busy. Use an independent user schedule for pressure checks. Require current consent, producer evidence, stable identity and verified inactivity before removing disposable data in place. Recheck each bounded batch, journal interruptions and report the measured free-space change separately from estimates.

## Alternatives considered

- Requiring agent hooks and a central destination misses existing files, other shells and tools that choose their own output paths.
- Expanding daily quarantine preserves undo but cannot provide immediate headroom on the same drive.
- Deleting directories by name or age risks project files and active build state. Leave uncertain items for review.

## Consequences

### Positive

A developer can protect multiple drives without changing build paths or shell profiles. Simultaneous participating jobs share capacity. Existing managed-folder and quarantine permissions keep their meaning.

### Negative

Permanent removal has no undo and can increase rebuild time. Reservations count the entire requested growth until release. An external writer, an unavailable drive or insufficient proven disposable data can leave the reserve unmet.

### Neutral

Optional routing remains available under Advanced. Tools without a verified way to prune only an approved cache provide review information. A failed or interrupted cleanup needs fresh authorization before another removal attempt.

## References

- [Archived proposal](../../openspec/changes/archive/2026-12-16-protect-developer-storage/proposal.md)
- [Developer Storage specification](../../openspec/specs/developer-storage/spec.md)
