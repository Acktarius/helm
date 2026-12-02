## Why

Helm's Multi-Rename Tool (`Ctrl+M`) already ships masks (`[N]`, `[E]`, `[C]`), regex search/replace, counters, case transforms, live preview, collision checks, and global undo. Three classic Total Commander multi-rename capabilities remain (`docs/roadmap.md` R5): saving/loading reusable rename presets, expanding timestamp / parent-folder / substring / EXIF metadata tokens, and editing the proposed rename list in the user's external editor for arbitrary ad-hoc transformations.

## What Changes

- **Saved Multi-Rename Presets:** persist named `MultiRenameRules` presets in a versioned TOML store (`multi_rename_presets.toml`) with commands (`file.multi_rename.preset_save`, `preset_load`, `preset_delete`) and `Query::MultiRenamePresets` across CLI, Desktop, and TUI.
- **Extended Mask Tokens (Dates, Parent, Slices, Bounded EXIF):**
  - Substring slices on name/extension/parent (`[N1-5]`, `[N3-]`, `[N-4]`, `[P]` parent folder name).
  - File modification timestamp tokens (`[Y]`, `[M]`, `[D]`, `[h]`, `[m]`, `[s]`, `[YMD]`, `[hms]`) derived from entry metadata without extra I/O.
  - Opt-in bounded EXIF/image metadata tokens (`[exif.date]`, `[exif.ymd]`, `[exif.width]`, `[exif.height]`, `[exif.camera]`) read lazily off the listing path only when referenced by the active mask, with explicit fallback (`""` or configurable default) and bounded header-read caps (untrusted input safe).
- **Edit Names in External Editor:** `file.multi_rename.edit_names_begin` writes the current proposed basenames (one per line, UTF-8) to a private temp file and launches the configured F4 editor; `file.multi_rename.edit_names_import` reloads edited lines back into the live preview as explicit per-row overrides, strictly validating line count, filename legality, and collisions before `file.multi_rename.apply` can execute.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `multi-rename`: add saved presets, substring/parent/date/bounded-EXIF mask tokens, and external-editor name-list round-trip into the existing preview/collision/undo pipeline.
- `desktop-multi-rename`: add preset selector/save/delete bar, token picker menu, and "Edit names…" external-editor round-trip controls.
- `frontend-api`: additive preset store queries/commands, explicit override names on preview/apply, and EXIF-loading indicator fields.

## Impact

- `crates/helm-core`: preset TOML store, extended mask tokenizer/evaluator, bounded lazy EXIF reader (evaluate pure-Rust `kamadak-exif` / lightweight EXIF parser against `docs/tech-stack.md` before adding), external-editor name-list session, updated snapshots.
- `crates/helm-api`: additive `MultiRenamePreset`, `Query::MultiRenamePresets`, override list args, snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: CLI `--preset` and `multi-rename presets` subcommands, Desktop/TUI preset bar, token hints, and Edit Names flow.
- Docs: update `docs/user-guide.md`, `docs/tc-migration.md`, and `docs/roadmap.md` (R5).

## Decision record

This change is recorded as ADR-0159 (docs/adr/0159-multi-rename-reads-image-metadata-lazily-from-a-bounded-header.md).
