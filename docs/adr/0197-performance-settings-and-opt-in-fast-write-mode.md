# 0197. Performance settings section and opt-in fast write mode

- **Status**: Accepted
- **Date**: 2026-12-13
- **Area**: Performance / Settings / Operations / VFS
- **Related**: ADR-0014, ADR-0176, ADR-0186, ADR-0187, ADR-0195, ADR-0196, [performance-settings-fast-mode](../../openspec/changes/archive/2026-12-13-performance-settings-fast-mode/proposal.md)

## Context

Helm's default transfer path (ADR-0014 + ADR-0186) guarantees two strong safety properties for every copied or unpacked file:

1. **Atomic staged publication:** every file is written into a hidden `.helm-staging.*` sibling file and atomically renamed into place, so a mid-copy crash never leaves a half-written file at the destination name.
2. **Provable per-file undo:** every newly created or overwritten file is hashed with BLAKE3 and verified after publication (`streamed_file_proof` / post-close identity observation), enabling safe Undo.

For large files and normal day-to-day transfers these safeguards have negligible overhead. For bulk small-file copies (e.g. 10,000 × 5 KB files) and bulk archive extraction (e.g. 1,000-file ZIP unpack) on Windows NTFS, however, the extra metadata operations per file (create staging file + rename + post-close open + handle identity check + BLAKE3 hash) make Helm roughly 3.9×–4.9× slower than native tools (`robocopy /E /MT:8`, `tar -xf`) that write brand-new files directly in a single open/create pass without staging or undo proofs.

Separately, ADR-0196 introduced an opt-in elevated Windows NTFS MFT/USN volume scanner gated only by an environment variable (`HELM_NTFS_MFT_SCAN=1`), leaving users without a discoverable, reviewable setting in the UI or `helm-cli settings`.

Users who value raw speed for bulk copies and archive extraction want an explicit way to choose pure speed over staging/undo safety, while keeping Helm's safe defaults untouched for everyone else.

## Decision

Introduce a dedicated **`[performance]` settings section** across `helm-core`, `helm-api`, `helm-cli`, `helm-desktop`, and `helm-tui` (following [`docs/settings-ux.md`](../settings-ux.md)), containing two opt-in settings:

1. **`performance.write_mode`** — `"safe"` (default) or `"fast"`:
   - **`safe` (default):** Preserves ADR-0014 and ADR-0186 completely — hidden `.helm-staging.*` staging, atomic rename publication, and per-file BLAKE3 undo proofs.
   - **`fast` (opt-in):** Applies **only to brand-new destinations** (`no_replace == true`) when transfer verification (`verify`) is off:
     - **Direct creation without staging:** `LocalProvider::fast_copy` and `LocalProvider::write` open the destination directly with exclusive creation (`File::create_new` / Windows `CopyFileExW` with `COPY_FILE_FAIL_IF_EXISTS` / Unix `open(O_CREAT|O_EXCL)`), skipping `.helm-staging.*` creation and rename.
     - **No per-file undo proof:** Skips BLAKE3 hashing and post-close destination re-open/identity verification, recording the mutation cleanly as irreversible (`fast write mode skips per-file undo proofs`).
     - **One-shot CLI override:** `helm-cli copy --fast` and `helm-cli unpack --fast` opt a single job into fast write mode without mutating persistent settings.
   - **Hard invariants that NEVER relax in `fast` mode:**
     - **Overwrites stay atomic:** Replacing an existing file (`no_replace == false`) ALWAYS uses `.helm-staging.*` staging, overwrite backup stashing, and atomic rename — an interrupted overwrite can never corrupt an existing file.
     - **Verified transfers stay staged:** Any job with `--verify` / `verify: true` (ADR-0176) ALWAYS stages and checks read-back before publishing.
     - **Conflict detection stays atomic:** `create_new` / `COPY_FILE_FAIL_IF_EXISTS` atomically refuses existing occupants with `AlreadyExists` before writing a byte, preserving Ask / Skip / Rename / Overwrite policies.
     - **Containment and cleanup stay active:** Symlink/path-traversal refusal (ADR-0187), owned-internal-path guards, shared `RootMutationLock` + `bound_root.revalidate()` (ADR-0195), and error/cancel removal of any partial file created by the current attempt remain enforced.
2. **`performance.ntfs_mft_scan`** — `false` (default) or `true`:
   - Promotes the opt-in elevated Windows NTFS MFT/USN volume scanner from ADR-0196 into structured `settings.toml` alongside `HELM_NTFS_MFT_SCAN=1` (either enables it).
   - Retains the exact transparent fallback to the parallel directory walker when unprivileged, non-NTFS, or non-Windows.

## Alternatives considered

- **Making direct writes the global default:** Rejected — silently breaks ADR-0014 crash-atomicity and ADR-0186 Undo for users who expect safe defaults.
- **Disabling staging on overwrites too:** Rejected — an interrupted overwrite would truncate or corrupt an existing file. Overwrites are rare in bulk tree copies/unpacks, so keeping them atomic costs essentially nothing on the hot path while preserving data integrity.
- **Separate toggles for staging and undo proofs:** Rejected — adds knob clutter without a clear user mental model. A single plain-language `Write mode: Safe (default) / Fast` choice cleanly expresses the reliability-vs-speed tradeoff.

## Consequences

### Positive

- Users can choose **Safe** (default: atomic staging + Undo) or **Fast** (opt-in: direct new-file writes, matching/beating native `robocopy` and `tar` on bulk small-file copies and ZIP extraction).
- Overwriting existing files, `--verify`, symlink containment, and conflict policies remain 100% protected in both modes.
- Both performance toggles are discoverable in Desktop Settings, TUI Settings, and `helm-cli settings show/set --json --dry-run`.

### Negative

- In `fast` mode, an abrupt process crash or power loss mid-file can leave a partial new file at the destination (matching `robocopy`, `cp`, and `tar`), and newly copied/unpacked files cannot be undone through Helm's Undo stack.

### Neutral

- `settings.toml` stays backward-compatible via `#[serde(default)]`.
- `helm-api` schema snapshots and generated desktop TypeScript types add the additive `performance` settings fields.

## References

- [ADR-0014](0014-staging-is-hidden-behind-the-provider-surface.md)
- [ADR-0176](0176-verify-transfers-before-publishing.md)
- [ADR-0186](0186-undo-is-a-bounded-lifo-stack-with-provable-redo.md)
- [ADR-0187](0187-unpack-and-archive-test-are-engine-jobs-with-strict-containment.md)
- [ADR-0195](0195-shared-exclusive-local-mutation-lock.md)
- [ADR-0196](0196-opt-in-ntfs-mft-volume-scanner.md)
- [settings-ux.md](../settings-ux.md)
- [agent-settings-guide.md](../agent-settings-guide.md)
- [performance-plan.md](../performance-plan.md)
