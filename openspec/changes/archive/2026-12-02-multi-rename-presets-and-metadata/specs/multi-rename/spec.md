## ADDED Requirements

### Requirement: Named multi-rename presets persist in a versioned core store
Helm SHALL persist named `MultiRenameRules` presets in a versioned `multi_rename_presets.toml` store managed by `helm-core`, exposing `file.multi_rename.preset_save`, `file.multi_rename.preset_load`, `file.multi_rename.preset_delete`, and `Query::MultiRenamePresets`. Malformed preset files SHALL fail loudly with typed errors rather than silently overwriting user data.

#### Scenario: Saved preset reloads identical rename rules
- **WHEN** a user saves a preset named `"photo-dates"` with mask `[YMD]_[N]_[C].[E]` and later loads `"photo-dates"`
- **THEN** the loaded rules match the saved mask, regex flag, counter settings, and case transform exactly

### Requirement: Mask expands substring slices, parent folder, timestamps, and lazy EXIF tokens
`MultiRenameRules` mask expansion SHALL support:
- 1-based Unicode character slices on name/extension/parent (e.g., `[N1-5]`, `[N3-]`, `[N-4]`, `[P]`),
- entry modification timestamp tokens (`[Y]`, `[M]`, `[D]`, `[h]`, `[m]`, `[s]`, `[YMD]`, `[hms]`), and
- bounded lazy EXIF/image tokens (`[exif.date]`, `[exif.ymd]`, `[exif.width]`, `[exif.height]`, `[exif.camera]`) read from file headers ONLY when referenced in the mask.
Files lacking EXIF metadata or containing corrupt EXIF headers MUST NOT panic and SHALL expand missing EXIF tokens to empty string while flagging an informational note on the preview row.

#### Scenario: Timestamp and substring tokens format proposed names
- **WHEN** preview runs on `vacation_photo.jpg` (mtime `2026-07-14 09:05:03` in parent `trip`) with mask `[YMD]_[P]_[N1-8].[E]`
- **THEN** the proposed basename is `20260714_trip_vacation.jpg`

#### Scenario: EXIF tokens do not read files unless referenced
- **WHEN** preview runs with mask `[N]_[C].[E]` (no `[exif.*]` tokens)
- **THEN** zero file content reads are performed against the VFS

#### Scenario: Corrupt EXIF header never panics
- **WHEN** preview runs with mask `[exif.ymd]_[N].[E]` over a truncated JPEG fixture
- **THEN** preview completes without panic and falls back cleanly for the missing EXIF date

### Requirement: Multi-rename supports editing proposed names in the external editor
Helm SHALL expose `file.multi_rename.edit_names_begin` (exporting the current ordered proposed basenames to a private temp file and launching the configured F4 editor) and `file.multi_rename.edit_names_import` (loading edited lines back as explicit per-row overrides into the live preview). Import MUST reject mismatched line counts with a typed error, and every imported name MUST pass the same filename validation, collision detection, single-job `MultiRename` apply, and global undo guarantees as rule-generated names.

#### Scenario: Edited names import into preview and apply cleanly
- **WHEN** a 2-file preview is exported, edited to `alpha.txt` and `beta.txt`, imported, and applied
- **THEN** preview marks both rows `Ok` and `file.multi_rename.apply` renames both files as one undoable job

#### Scenario: Line-count mismatch is refused on import
- **WHEN** a 3-file exported list is edited down to 2 lines and imported
- **THEN** import fails with a typed line-count mismatch error and existing preview targets remain unchanged
