## Why

Total Commander users unpack archives directly from the file list with `Alt+F9` (often extracting multiple selected archives each into its own subfolder), verify archive integrity with `Alt+Shift+F9`, and pack into `.7z` alongside `.zip` and `.tar.gz`. Today Helm can browse archives and pack `.zip`/`.tar`/`.tar.gz`, but unpacking requires manually entering each archive and running `F5` Copy, there is no integrity-test workflow, and `.7z` creation is refused.

## What Changes

- **First-class Unpack job and `file.unpack` command (`Alt+F9`):** extract one or more selected supported archives (`.zip`, `.tar`, `.tar.gz`, `.tgz`, `.7z`, and feature-gated `.rar`) to a target directory (defaulting to the inactive pane), with options for:
  - `each_to_separate_subdir: bool` (extract each archive into `<dest>/<archive-stem>/`),
  - `preserve_paths: bool` (default `true`; when `false`, extract leaf names flat into destination),
  - optional member wildcard filter (e.g. `*.pdf`),
  - full `ConflictPolicy` integration (`Ask`, `Overwrite`, `OverwriteOlder`, `Skip`, `Fail`) and path-traversal / zip-slip containment.
- **First-class Archive Integrity Test (`file.archive_test`, `Alt+Shift+F9`):** stream-verify one or more selected archives without writing extracted files to disk, reporting ok, corrupt/CRC mismatch, encrypted/unsupported, and unreadable members in a bounded job result.
- **`.7z` creation in `archive-pack`:** allow `.7z` destination archives in `JobRequest::Pack` and `file.pack`, honouring atomic staging/publish, byte progress, cancellation, and `ConflictPolicy`.
- **Headless CLI, Desktop, and TUI support:** `helm-cli unpack`, `helm-cli archive-test`, `helm-cli pack ...out.7z`, plus desktop and TUI `Alt+F9` Unpack and `Alt+Shift+F9` Test Archive dialogs.

## Capabilities

### New Capabilities

- `archive-unpack`: First-class unpack and archive integrity test jobs, options, path-traversal safety, and workspace commands.

### Modified Capabilities

- `archive-pack`: accept `.7z` as a supported pack destination format alongside `.zip`, `.tar`, `.tar.gz`, and `.tgz`.
- `operation-engine`: add `Unpack` and `TestArchive` first-class engine job requests with bounded progress, checkpointing, cancellation, and undo receipts (for `Unpack`).
- `keymap`: bind `Alt+F9` to `file.unpack` and `Alt+Shift+F9` to `file.archive_test`.
- `frontend-api`: additive `UnpackArgs`, `ArchiveTestArgs`, and bounded archive-test report query/event shapes.

## Impact

- `crates/helm-vfs`: `.7z` writer support (evaluating `sevenz-rust` / `sevenz-rust2` per `docs/tech-stack.md` before adding/updating dependencies) and streaming archive verification helpers.
- `crates/helm-ops`: `JobRequest::Unpack` and `JobRequest::TestArchive`, zip-slip sanitizer, conflict & undo receipt wiring.
- `crates/helm-core` & `crates/helm-api`: `file.unpack`, `file.archive_test`, `default.toml` bindings, snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: CLI subcommands and Unpack / Test Archive UI dialogs.
- Docs: update `docs/tc-migration.md`, `docs/user-guide.md`, and `docs/roadmap.md`.

## Decision record

This change is recorded as ADR-0187 (docs/adr/0187-unpack-and-archive-test-are-engine-jobs-with-strict-containment.md).
