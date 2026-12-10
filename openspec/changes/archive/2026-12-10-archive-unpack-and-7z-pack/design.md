## Context

See `proposal.md` — Why. `helm-vfs` already implements archive sniffing and read/list providers for `.zip`, `.tar`, `.tar.gz`, `.tgz`, `.7z`, and feature-gated `.rar`, and `helm-ops` already owns `JobRequest::Pack` (ADR-0030), atomic publish (ADR-0012), parked conflict resolution (ADR-0022), and semantic undo receipts (ADR-0084).

## Goals / Non-Goals

**Goals:**
- Make unpacking one or many archives a single queueable, resumable, conflict-aware `helm-ops` job with strict zip-slip containment.
- Support `.7z` packing with the exact same staging and cancellation guarantees as `.zip` and `.tar.gz`.
- Keep archive verification (`TestArchive`) strictly read-only and streaming (no temp extraction to disk).

**Non-Goals:**
- Creating `.rar` archives (RAR remains optional read-only per ADR-0031).
- Password-protected archive decryption/creation (encrypted archives continue returning a typed refusal until a separate password-prompt change is scoped).
- Modifying `.7z` in place via `VfsProvider::write` (`.7z` remains read-only for mount writes; `file.pack` writes a fresh `.7z` atomically).

## Decisions

1. **Unpack runs through `helm-ops` over the VFS mount/provider abstraction, not a shell helper.**
   - *Rationale:* Gives identical progress, pause/resume/cancel, parked `ConflictPolicy`, undo receipts, and `FakeVfs` fault-injection coverage (P1/P2/P4) for local, SFTP, and nested archives.
   - *Alternative rejected:* Extracting directly with OS tools or bypassing the engine would drop conflict handling, undo, and cross-mount unpack (e.g., unpack an archive directly onto SFTP).

2. **Strict archive member path normalization and containment.**
   - *Rationale:* Every member path is normalized (`\` → `/`, strip leading `/`), rejecting `..` segments, Windows drive prefixes, NUL bytes, and symlinks pointing outside the extraction root before creating any destination entry. Hostile members fail as typed per-item errors (never panicking or escaping destination).

3. **`each_to_separate_subdir` derives the subfolder name deterministically from the archive stem.**
   - *Rationale:* Compound extensions `.tar.gz` strip both suffixes (`foo.tar.gz` → `foo`); single extensions strip one (`foo.zip` → `foo`). When unpacking multiple archives, each gets its own destination root so members from different archives never silently collide.

4. **`TestArchive` streams decompressed bytes into a sink while verifying format CRCs/checksums.**
   - *Rationale:* Uses constant bounded memory (P1) and never writes to disk. Captures a bounded summary (checked count, ok count, failed/encrypted/unsupported list capped with overflow counter) readable via `Query` and CLI JSON.

5. **`.7z` packing uses pure-Rust LZMA2 via the already-evaluated 7z crate family.**
   - *Rationale:* Avoids external `7z` binary dependencies across Windows/Linux/macOS while keeping atomic temp-file staging and `atomic_publish` on the destination provider. Check `docs/tech-stack.md` and license/MSRV before finalizing crate choice in implementation.

## Risks / Trade-offs

- [Zip bombs or huge uncompressed ratios during unpack/test] → Surface continuous byte progress and honor cancellation at every chunk boundary so users can cancel immediately; apply decompression sanity checks during `TestArchive` and report corrupt streams cleanly.
- [Flattening paths (`preserve_paths = false`) creates name collisions inside one archive] → Route every extracted file through `ConflictPolicy` (Ask/Overwrite/OverwriteOlder/Skip/Fail) so collisions are never silently overwritten.
- [LZMA2 compression speed on single-core or large trees] → Run inside the engine worker pool (off the UI/listing thread), report member-byte progress continuously, and support immediate cancellation before publish.
