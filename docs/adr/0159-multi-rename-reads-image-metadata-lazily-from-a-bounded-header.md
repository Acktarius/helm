# 0159. Multi-rename reads image metadata lazily from a bounded header

- **Status**: Accepted
- **Date**: 2026-12-02
- **Area**: Core multi-rename and frontend API
- **Related**: [ADR-0045](0045-multi-rename-one-job-reverse-undo.md), [ADR-0084](0084-global-undo-is-one-durable-operation-slot.md) and [the archived change](../../openspec/changes/archive/2026-12-02-multi-rename-presets-and-metadata/proposal.md)

## Context

Multi-rename masks can now include image fields such as `[exif.date]` and `[exif.camera]`. These come from untrusted files and can be requested for thousands of entries at once. Listing must stay fast (P1), and the existing preview → collision check → single job → undo pipeline must stay the only way a rename happens.

## Decision

Core reads image metadata only when the active mask contains an `[exif.*]` token. One cancellable worker per workspace reads at most 256 KiB from the start of each regular file through the VFS and parses it with `kamadak-exif` 0.6.2, without decoding pixels. A newer preview or `file.multi_rename.cancel` discards older results.

While the worker runs, the preview reports `metadata_pending`, and `file.multi_rename.apply` refuses with `MultiRenameMetadataPending`. Every frontend previews, waits until `metadata_pending` clears, then applies the same rules. Missing or corrupt metadata expands to empty text, and the row carries a note.

## Alternatives considered

- Read metadata during listing. This would make every directory listing pay for image parsing and break the listing budget.
- Read whole files or decode images (e.g. through an image crate). Unbounded reads on untrusted input; much larger dependency surface.
- Hand-written EXIF parser. Less code to vendor, but TIFF/IFD edge cases are where parsers fail on hostile input; a maintained, panic-free pure-Rust parser over a capped buffer is the safer trade.
- Apply could wait for metadata itself. That hides a blocking wait inside a command and diverges from what the user saw in the preview.

## Consequences

### Positive

Masks without image tokens issue zero extra reads, and tests count them. Hostile headers cost at most 256 KiB per file and produce empty fields rather than errors. Apply always renames to the names that were shown.

### Negative

Scripted callers (the CLI) must poll the preview before applying. Fields stored beyond the first 256 KiB are not seen.

### Neutral

Presets and edited-name imports reuse the same preview validation; neither bypasses collision checks or undo.

## References

- [Multi-rename contract](../../openspec/specs/multi-rename/spec.md) and [frontend API contract](../../openspec/specs/frontend-api/spec.md)
- [Tech stack: `kamadak-exif`](../tech-stack.md)
