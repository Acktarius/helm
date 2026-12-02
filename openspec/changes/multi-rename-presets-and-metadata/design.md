## Context

See `proposal.md` — Why and `docs/roadmap.md` R5. `multi-rename` already executes purely in core without writes until `file.multi_rename.apply` submits a single `JobRequest::MultiRename` with collision validation and global undo (ADR-0045 / ADR-0084). Every addition in this change flows through that exact preview → collision-check → single-job → undo pipeline.

## Goals / Non-Goals

**Goals:**
- Preserve 100% backward compatibility with existing `MultiRenameRules` and `[N]`/`[E]`/`[C]` masks.
- Keep EXIF/media reads strictly lazy (triggered ONLY when the mask actually contains `[exif.*]`), bounded (read only header bytes up to 256 KiB per file), cancellable, and off the listing path (P1).
- Never bypass collision checks, invalid-name validation, or undo when importing names from an external editor.

**Non-Goals:**
- Arbitrary scripting languages (Lua/JS) inside rename masks (plugin layer is R14).
- Writing/editing EXIF tags inside image files (read-only metadata extraction only).
- Importing TC's proprietary `wincmd.ini` `[rename]` sections in this change (can be a small follow-up if requested).

## Decisions

1. **Separate versioned `multi_rename_presets.toml` store (matching ADR-0047 / ADR-0053 / ADR-0078).**
   - *Rationale:* Keeps `settings.toml` uncluttered and allows clean atomic writes, validation, and hand-editing/diffing of presets. Schema v1 stores `name`, `mask`, `search`, `replace`, `regex`, `counter_start`, `counter_step`, `counter_width`, and `case`.

2. **Deterministic TC-compatible token grammar.**
   - *Rationale:* `[N1-5]` uses 1-based inclusive character indices (Unicode scalar values, never splitting UTF-8 code points); `[N-4]` takes the last 4 characters; `[P]` is the immediate parent directory basename; `[Y]`/`[M]`/`[D]`/`[h]`/`[m]`/`[s]`/`[YMD]`/`[hms]` format entry mtime in local time (or UTC when requested in tests via injected timezone/clock). Unrecognized `[...]` tokens stay literal or fail validation consistently — prefer explicit validation warning/error on malformed slice syntax (`[N5-2]`) while keeping literal brackets like `[draft]` safe!

3. **External-editor bulk rename is an explicit two-step Export → Import into preview.**
   - *Rationale:* Because GUI editors return immediately, Helm writes a private temp file (UTF-8, one proposed basename per line, same order as preview) and launches the F4 editor. The dialog displays "Reload edited names" / auto-detects file modification and imports the lines into `explicit_overrides: Vec<String>`.
   - *Validation:* Line count MUST equal source count (ignoring a single trailing newline). Any mismatch, empty line, path separator (`/`, `\`), or collision marks the preview invalid and refuses Apply until fixed or cleared.

## Risks / Trade-offs

- [Malformed JPEG/TIFF/HEIF EXIF headers in untrusted images] → Parse strictly with bounded reads (≤ 256 KiB header prefix), no `unwrap`/`panic!`, and fuzz/unit test truncated/corrupt headers so bad files simply yield empty EXIF fields and a warning badge.
- [User selects 20,000 photos and types `[exif.date]`] → Run EXIF extraction on a cancellable background worker that updates preview rows incrementally (re-running collision checks on completion) and keeps typing responsive.

## Core interfaces

- `Query::MultiRenamePresets` returns the preset name and complete rules for each saved entry. `preset_save` takes `{name, rules}` and replaces any entry with the same case-sensitive name. `preset_load` and `preset_delete` take `{name}`. Loading runs a preview for the current selection. The TOML file sits beside `settings.toml`.
- `file.multi_rename.preview` and `file.multi_rename.apply` accept optional `explicit_names` in the preview's source order. The preview query reports `metadata_pending`, `editor_ready`, `editor_import_failed`, optional `explicit_names`, and an optional informational note per row.
- With image tokens, query the preview until `metadata_pending` clears, then apply the same rules. One worker per workspace reads up to 256 KiB from each regular file. A newer preview or `file.multi_rename.cancel` discards obsolete results. `[exif.date]` expands to `YYYY-MM-DD` and `[exif.ymd]` expands to `YYYYMMDD`.
- `edit_names_begin` and `edit_names_import` take no arguments. The first opens a private UTF-8 names file in the F4 editor. A reload reapplies those names to the captured sources without changing the saved rules. The names file is removed after applying, restarting the preview, or canceling.
