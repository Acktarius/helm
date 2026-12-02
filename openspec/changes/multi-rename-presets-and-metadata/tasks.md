## 1. Presets store and token engine (`helm-core`)

- [x] 1.1 Implement versioned `multi_rename_presets.toml` store (`save`, `load`, `delete`, list) in `helm-core` with atomic writes and schema validation; verify `cargo test -p helm-core multi_rename`.
- [x] 1.2 Extend `MultiRenameRules` tokenizer/evaluator with `[N1-5]`/`[N-4]` Unicode slices, `[P]` parent name, `[Y]`/`[M]`/`[D]`/`[h]`/`[m]`/`[s]`/`[YMD]`/`[hms]` timestamps, and bounded lazy EXIF header extraction (justifying any new crate against `docs/tech-stack.md`); verify unit tests cover work-counting (zero VFS reads without `[exif.*]`), UTF-8 slicing, and corrupt EXIF fixtures.
- [x] 1.3 Implement `file.multi_rename.edit_names_begin` and `file.multi_rename.edit_names_import` using private temp files and the injectable `FakeEditor` port, enforcing line-count, legality, and collision validation; verify `cargo test -p helm-core`.
- [x] 1.4 Update `helm-api`, command registry, and snapshots; verify `cargo test -p helm-api`.

## 2. CLI, Desktop, TUI, and docs

- [x] 2.1 Add `helm-cli multi-rename presets` and `--preset` / `--names-file` options with end-to-end integration tests in `cargo test -p helm-cli`.
- [x] 2.2 Regenerate desktop API types and add preset controls, token picker, and Edit Names workflow to the desktop Multi-Rename dialog; verify Vitest tests, contrast gate, and `vite build`.
- [x] 2.3 Add preset selection and token support to the TUI Multi-Rename screen; verify `cargo test -p helm-tui`.
- [x] 2.4 Update `docs/user-guide.md`, `docs/tc-migration.md`, and `docs/roadmap.md` (R5); verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
