## 1. Platform process runner and VCS client probe (`crates/helm-platform`)

- [x] 1.1 Add `crates/helm-platform/src/process_runner.rs` with `ProcessSpec`, `TempListFileSpec` (UTF-16LE BOM / UTF-8 newline-delimited temp files with cleanup on spawn failure and 24 h stale cleanup helper), `ProcessRunner` trait, `OsProcessRunner`, and `FakeProcessRunner`; verify with `cargo test -p helm-platform process_runner --jobs 2 -- --test-threads=2`.
- [x] 1.2 Add `crates/helm-platform/src/vcs_clients.rs` with `VcsClientProbe`, Windows registry/ProgramFiles/`PATH` detection for `TortoiseGitProc.exe` and `TortoiseProc.exe` (independent of `git.exe`/`svn.exe`), `Unavailable` on non-Windows hosts, cached lazy lookup, and `FakeVcsClientProbe`; verify with `cargo test -p helm-platform vcs_clients --jobs 2 -- --test-threads=2`.
- [x] 1.3 Add Tortoise argv builder unit tests covering single-path `/path:`, multi-path `/pathfile:` + `/deletepathfile`, spaces, quotes, `&`, `;`, Unicode, trailing backslashes, and UNC paths; verify with `cargo test -p helm-platform vcs_clients --jobs 2 -- --test-threads=2`.

## 2. Cached repo ancestry helpers (`crates/helm-vcs`)

- [x] 2.1 Expose pure-filesystem `git_ancestor_root(dir: &Path) -> Option<PathBuf>` (handling `.git` dir/file and excluding paths inside `.git`) and `svn_ancestor_root(dir: &Path) -> Option<PathBuf>` (checking `.svn/wc.db`) plus nearest-root selection for nested repos without spawning subprocesses; verify with `cargo test -p helm-vcs ancestor --jobs 2 -- --test-threads=2`.

## 3. API contract and schema snapshot (`crates/helm-api`)

- [x] 3.1 Add additive `VcsQuickActionProvider`, `VcsQuickActionKind`, `VcsQuickActionPlan`, `VcsQuickActionsAvailability` fields on `TabSnapshot` / `VcsSettingsSnapshot` (`quick_actions: bool`, default `true`), `SettingsUpdateExtras` support, and command/query payloads; update the `helm-api` public schema snapshot and verify with `cargo test -p helm-api --jobs 2 -- --test-threads=2`.

## 4. Settings store, command catalog, and target validation (`crates/helm-core`)

- [x] 4.1 Add additive `[vcs] quick_actions` (default `true`) to `VcsSettings`, `RawVcsSettings`, `settings.toml.example`, `health_settings.rs`, and error hints; verify absent-defaults, round-trip, and independence from `vcs.git`/`vcs.svn` with `cargo test -p helm-core --lib settings --jobs 2 -- --test-threads=2`.
- [x] 4.2 Register all primary and secondary `vcs.git.*` and `vcs.svn.*` commands in `crates/helm-core/src/command/catalog.rs` with no default chords, plain-language titles, and bindable argument schemas; verify with `cargo test -p helm-core --lib catalog --jobs 2 -- --test-threads=2`.
- [x] 4.3 Implement core target resolution, context-scope validation, gating checks, dry-run plan construction, and detached launch dispatch using `ProcessRunner` and `VcsClientProbe` (refusing non-local/archive/virtual, stale scopes, mixed repo roots, and multi-file `diff`/`log`); verify with fake-runner unit tests via `cargo test -p helm-core --lib vcs_quick_actions --jobs 2 -- --test-threads=2`.
- [x] 4.4 Cache per-tab `(git_root, svn_root)` ancestry off the listing/menu path and surface bounded availability flags on tab snapshots without spawning subprocesses on listing or context-menu open; verify with `cargo test -p helm-core --lib --jobs 2 -- --test-threads=2`.

## 5. Headless CLI proof (`apps/helm-cli`)

- [x] 5.1 Wire `vcs.quick_actions` into `helm-cli settings get/set/show` (`--dry-run --json`) and add `helm-cli vcs run <git|svn> <action> [paths...] [--dry-run] [--json]` printing the resolved executable, argv, working directory, or typed gating reason; verify with CLI integration tests via `cargo test -p helm-cli --test integration vcs_quick_actions:: --jobs 2 -- --test-threads=2` and `settings_json_dry_run::`.

## 6. Desktop and TUI integration (`apps/helm-desktop`, `apps/helm-tui`)

- [x] 6.1 Regenerate `apps/helm-desktop/frontend/src/generated/api.ts` (`npm run generate:api`) and add flat separator-delimited Git and SVN primary action groups to `contextMenuModel.ts` and `folderContextMenu.ts` (no nested submenu; omitted when unavailable; `Diff…` gated on single-file target); verify with Vitest context-menu tests.
- [x] 6.2 Wire desktop `Ctrl+P` command palette hints (disabled with actionable setup hint when unavailable; no automatic terminal fallback), focus-return background VCS refresh when `vcs.git`/`vcs.svn` is enabled, and Settings → Version control **Quick VCS actions** toggle with **Reset to default** and `settingsSearch.ts` entry; verify with `tsc --noEmit`, `vite build`, and affected Vitest suites.
- [x] 6.3 Wire **Quick VCS actions** into `apps/helm-tui` Settings → Version control and palette availability/disabled hint; verify with `cargo test -p helm-tui --jobs 2 -- --test-threads=2`.

## 7. Documentation and full verification

- [x] 7.1 Update `docs/developer-tools-plan.md` (recording the four-model joint decision and moving external VCS launcher quick actions into the active plan), `docs/settings-ux.md`, `docs/agent-settings-guide.md`, and `docs/user-guide.md`.
- [x] 7.2 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets --jobs 2 -- -D warnings`, workspace tests (excluding CLI soak), and frontend checks (`npm test` + `npm run build`); on Windows desktop verify real TortoiseGit/TortoiseSVN launch end-to-end and record outcome before archiving (with ADR creation per `archive-to-adr`).
