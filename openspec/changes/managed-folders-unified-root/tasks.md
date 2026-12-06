## 1. Unified Root Config, Per-Kind Auto-Pruning, and Schema (`helm-core`, `helm-api`)

- [x] 1.1 Extend `managed.toml` v1 config structs (`crates/helm-core/src/managed/config.rs`) with additive `kinds: Option<Vec<String>>` and `layout: RootLayout` (`flat` | `by-kind`) on `[[root]]`, `auto_quarantine` / `auto_purge` on `[[kind]]`, and `sessions.auto_env: bool`, keeping existing v1 files backward-compatible.
- [x] 1.2 Update `managed::report`, `managed::actions`, and `managed::plan` to inventory and allocate inside per-kind subfolders (`tmp/`, `scratch/`, `cache/`, `evidence/`, `worktree/`) for `by-kind` roots while preserving all confinement, pin, lease, live-process, open-file, and Git-worktree safety checks.
- [x] 1.3 Update `managed::settings_view` and `managed::describe` with plain-language descriptions, synonyms, and dry-run validation for unified roots, multi-kind selection, per-kind auto-prune rules, and `sessions.auto_env`; update `helm-api` contracts and snapshots.
- [x] 1.4 Add unit and `FakeVfs` tests covering unified all-kinds roots, subset-kinds roots, legacy flat-root compatibility, and per-kind vs per-root auto-prune resolution.

## 2. Automatic Tool Wiring and Reversible Shell Hook (`helm-platform`, `helm-core`, `helm-cli`)

- [x] 2.1 Implement auto-wiring when creating a unified root (`auto_configure_tools = true`): map unset `sessions.root`/`sessions.caches`/`sessions.scratch` to the root and enable all bundled tool profiles (`cargo`, `sccache`, `go`, `gradle`, `npm`, `pnpm`, `pip`, `uv`, `jest`, `vitest`, `playwright`).
- [x] 2.2 Inject the resolved managed session environment into `shell.open_terminal` (F9) and Command Dock child processes when `sessions.auto_env` is enabled, recording session close on Command Dock exit.
- [x] 2.3 Add reversible shell-profile marker-block installation behind a `helm-platform` trait (PowerShell, Bash, Zsh, Fish) and expose `helm-cli managed shell-hook print|install|remove [--dry-run] [--json]`.
- [x] 2.4 Add tests proving idempotent `install`, byte-exact `remove`, `--dry-run` no-write guarantee, and automatic env injection for Helm-launched terminals/commands.

## 3. Initial Discovery Scan and Undoable Intake (`helm-platform`, `helm-ops`, `helm-core`, `helm-cli`)

- [x] 3.1 Add cross-platform directory-link creation behind `helm-platform` (NTFS directory junctions without admin privileges on Windows; symlinks on POSIX) with safe rollback/removal support.
- [x] 3.2 Implement bounded, cancellable discovery scanning (`crates/helm-core/src/managed/intake.rs`) over user-selected local roots, detecting profile folders (`target/`, `.gradle/`, `node_modules/.vite`, `playwright-report/`, `test-results/`, `coverage/`, `node_modules/.pnpm`) and opt-in scratch/temp folders while skipping managed roots, `.git/`, symlinks, and `never_touch`.
- [x] 3.3 Classify candidates with measured sizes and recommended actions (`move`, `move_and_link`, `watch_in_place`), build digest-bound intake plans, and execute confirmed relocations through `helm-ops` with lease creation and global Undo (`file.undo`).
- [x] 3.4 Expose `helm-cli managed scan <ROOT>... [--json]` and `helm-cli managed intake <PLAN> [--dry-run] [--json]` and verify the full scan → confirm → move/link → undo product loop via `helm-cli`.

## 4. Quick Access and Desktop / TUI UX (`helm-api`, `helm-desktop`, `helm-tui`)

- [x] 4.1 Extend the shared `Locations` query in `helm-api` / `helm-core` with a `managed` group listing active managed roots and Quarantine, and render it in both Desktop's Locations menu and TUI's Locations picker.
- [x] 4.2 Add a direct **Managed Folders** entry to the Tools menu (with a cached reclaimable-space badge when a root crosses its threshold) and a bindable keymap command.
- [x] 4.3 Upgrade the Desktop **Add a managed location** wizard (`ManagedLocationWizard.tsx`) to default to **"All types (unified root)"** with optional multi-type selection, **"Auto-configure tools"** toggle, **"Pin to Favorites"** toggle, and a follow-up prompt to launch **Scan & Move**.
- [x] 4.4 Add the **Scan & Move** review dialog to `ManagedFoldersOverlay` (Desktop) and `helm-tui`, plus Settings controls for per-kind auto-pruning, Helm terminal auto-env, and external shell-hook preview/install/remove.
- [x] 4.5 Add frontend DOM tests (`ManagedFoldersSettings.dom.test.ts`, `ManagedFoldersOverlay.dom.test.ts`, Locations/Tools tests) and verify `helm-cli` + Desktop + TUI product loops.

## 5. Documentation and Verification

- [x] 5.1 Update `docs/user-guide.md`, `docs/running-helm.md`, `docs/managed-session-setup.md`, and `docs/agent-settings-guide.md` for unified roots, auto tool wiring, shell hooks, Scan & Move, and quick access.
- [ ] 5.2 Run workspace clippy, affected Rust crate tests (`helm-core`, `helm-api`, `helm-ops`, `helm-platform`, `helm-cli`, `helm-tui`), and frontend tests/CSS gates (`npm test` + `npm run build`).
