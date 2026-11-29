## Context

See `proposal.md` — Why. Helm's Properties dialog (`file-information` / ADR-0097) is intentionally read-only and delegates to the OS Properties window where available. Total Commander separates OS Properties (`Alt+Enter`) from its own batch **Change Attributes** dialog (which edits timestamps/flags across selections and subfolders, even over SFTP) and provides **Split / Combine** for moving large files across size-capped media or upload limits.

## Goals / Non-Goals

**Goals:**
- Keep attribute mutation provider-capability-driven so unsupported attributes (e.g., POSIX mode on Windows, Windows `archive` bit on Linux, or any mutation inside `.7z`/`.zip`) fail cleanly with clear reasons rather than silently succeeding.
- Guarantee `CombineFiles` publishes the reassembled file atomically (ADR-0012) so a missing part, checksum mismatch, or cancellation never leaves a truncated destination file.
- Keep `SplitFile` and `CombineFiles` streaming with constant memory (P1).

**Non-Goals:**
- Privilege elevation (`sudo`/UAC) or Windows ACL/NTFS security-descriptor editing (remains OS Properties territory).
- Ownership (`chown`) changes in this change.
- Splitting into self-extracting executables or encrypted volumes.

## Decisions

1. **Tri-state patch fields in `SetAttributesRequest`.**
   - *Rationale:* A batch Change Attributes dialog applies to mixed selections where some files are read-only and some are not. Each attribute (`mtime`, `atime`, `read_only`, `hidden`, `archive`, `posix_mode`) is `Option<Value>` (`None` = leave untouched), so changing only `mtime` never clobbers permissions or hidden flags.

2. **Attribute mutations are an undo barrier in global undo (for now).**
   - *Rationale:* Recursive attribute changes across thousands of files can touch heterogeneous original modes/timestamps; recording a barrier with a concise reason preserves ADR-0084's strict safety promise without inventing partial/lossy inverse receipts.

3. **Part naming and manifest compatibility for Split / Combine.**
   - *Rationale:* Default naming `<filename>.001`, `<filename>.002`, … (3-digit zero-padded, expanding to 4+ digits if >999 parts) matches Total Commander and `7z`/`hjsplit` conventions. Optional `.crc` (TC-compatible `filename=`, `size=`, `crc32=`) and/or `.sha256` manifest lets `CombineFiles` verify full-file integrity before atomic publish.

4. **Atomic staging for Combine; per-part atomic publish for Split.**
   - *Rationale:* `CombineFiles` streams all parts into one staged `atomic_publish` writer and computes the running checksum; if any part is missing, fails mid-read, or fails checksum verification, the staged handle is abandoned and the destination is untouched.

## Risks / Trade-offs

- [Changing Windows `hidden` or `read_only` uses Win32 `SetFileAttributesW` while Unix uses `chmod` and `utimensat`] → Isolate OS calls behind `LocalProvider` platform adapters with conformance tests covering both Windows and POSIX capability matrices (ADR-0015).
- [Accidental tiny split size on a multi-GB file could try to create 1,000,000 parts] → Validate `part_size >= 64 KiB` and cap maximum generated part count (e.g., 10,000 parts) before starting the job, returning `InvalidInput` with the computed part count.
