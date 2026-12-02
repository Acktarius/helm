## Why

Total Commander's Files menu provides two long-standing system-administration utilities that Helm does not yet cover: **Change Attributes / Timestamps** (batch-modifying timestamps, read-only/hidden flags, or POSIX permission bits, optionally recursively) and **Split / Combine Files** (splitting a large file into fixed-size parts with an integrity manifest and reassembling it atomically).

## What Changes

- **Change Attributes & Timestamps (`file.change_attributes`):**
  - Add an optional `set_attributes` capability on `VfsProvider` (returning `VfsError::Unsupported` honestly on providers that cannot mutate attributes, such as archives).
  - Implement a `ChangeAttributes` job in `helm-ops` supporting: explicit `mtime` / `atime` (or "now" / "copy from reference path"), Windows attributes (`read_only`, `hidden`, `archive`), POSIX mode bits (`chmod` numeric/symbolic mask), and optional `recursive: bool` with cancellation, progress, and per-item failure reporting.
- **Split & Combine Files (`file.split`, `file.combine`):**
  - Implement `JobRequest::SplitFile` in `helm-ops`: streams a single source file into fixed-size chunks (`<name>.001`, `<name>.002`, …) in the target directory (defaulting to the inactive pane), with an optional `.crc` / `.sha256` manifest, honoring `ConflictPolicy`, progress, cancellation, and atomic publish per part.
  - Implement `JobRequest::CombineFiles` in `helm-ops`: detects or accepts an ordered part list (`.001`, `.002`, …), streams and concatenates all parts into one destination file published atomically via `atomic_publish`, verifying the companion `.crc`/`.sha256` manifest when present and refusing corrupt/missing sequences before publish.
- **Headless CLI, Desktop, and TUI support:** `helm-cli chmod-attr` / `attributes`, `helm-cli split`, `helm-cli combine`, plus Desktop and TUI dialogs reachable from the command palette and Files menu.

## Capabilities

### New Capabilities

- `file-attributes-edit`: Core-owned batch attribute and timestamp mutation (`file.change_attributes`) over capable VFS providers with optional recursion.
- `file-split-combine`: Streaming, cancellable, checksum-verified file splitting (`file.split`) and atomic recombination (`file.combine`).

### Modified Capabilities

- `vfs-write`: add optional `set_attributes` provider mutation with capability declaration and honest `Unsupported` refusal.
- `operation-engine`: add `ChangeAttributes`, `SplitFile`, and `CombineFiles` first-class engine job requests.
- `frontend-api`: additive command args and attribute-capability metadata guarded by the schema snapshot.

## Impact

- `crates/helm-vfs`: `SetAttributesRequest` and `VfsProvider::set_attributes` (implemented on `LocalProvider` for Windows & Unix, `SftpProvider` for mtime/POSIX mode, and `FakeVfs`; `Unsupported` on archives).
- `crates/helm-ops`: `JobRequest::ChangeAttributes`, `JobRequest::SplitFile`, `JobRequest::CombineFiles`.
- `crates/helm-core` & `crates/helm-api`: `file.change_attributes`, `file.split`, `file.combine`, registry & API snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: CLI commands and Change Attributes / Split / Combine dialogs.
- Docs: update `docs/user-guide.md` and `docs/tc-migration.md`.

## Decision record

This change is recorded as ADR-0156 (docs/adr/0156-capability-gated-attribute-mutation-and-atomic-split-combine.md).
