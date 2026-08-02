## Context

MVP-PLAN Phase 6f: Space-computed directory sizes cached per listing; open
terminal here. Dir size was implemented in Phase 2a (`select.toggle_size`,
`compute_dir_size`, `DirectorySizeHandle` → `Row.size`, cancel on nav). Open
terminal has no seam yet; closest pattern is Phase 6d `EditorLauncher` /
`file.edit` + `to_os_path`.

## Goals / Non-Goals

**Goals:**

- Keep TC Space → `select.toggle_size` (toggle + async dir size, cached, cancel).
- helm-cli e2e proving size lands in `query window` without blocking dispatch.
- `shell.open_terminal` opens a detached platform terminal with cwd = pane dir
  when `to_os_path` succeeds; typed refuse otherwise.
- Injectable `TerminalLauncher` + Fake; env `HELM_TERMINAL` override; F9 binding.
- Mark Phase 6 6a–6f shipped and exit criteria headless-complete in MVP-PLAN.

**Non-Goals:**

- New `view.dir_size` command (duplicates Space).
- Embedded terminal / remote temp shell / GUI settings for terminal choice.
- Desktop/TUI chrome beyond queryable row size.
- Changing selection semantics (Insert vs Space).

## Decisions

1. **Keep `select.toggle_size` + Space** — TC contract already in ARCHITECTURE
   §7.1 and selection-model. User-suggested `view.dir_size` id rejected as a
   second surface.

2. **Command id `shell.open_terminal`** — shell/namespace for OS process
   helpers; pairs with future shell.* without colliding with `file.*`.

3. **Platform `TerminalLauncher`** — mirror `EditorLauncher`:
   `launch(program: &Path, cwd: &Path) -> Result<(), TerminalError>`.
   Os impl detached spawn with `.current_dir(cwd)`; Fake records `(program, cwd)`.

4. **Resolution** — `HELM_TERMINAL` when set non-empty; else platform default
   program path (Linux: `x-terminal-emulator` if resolvable else common
   fallbacks; keep MVP minimal — documented). Missing → typed NotConfigured
   with hint to set `HELM_TERMINAL`. Prefer env-first for CI stub authenticity
   (same as EDITOR e2e).

5. **Path gate** — active tab path via `to_os_path`; Unsupported → domain error
   with action hint (use a local Location). Pane must be a directory path
   (always true for tab cwd).

6. **Keybinding `F9`** — unbound in default.toml; TC has no universal chord for
   “open terminal here.” Document as Helm default; rebindable.

7. **CLI** — `helm-cli terminal` (alias `open-terminal`) one-shot on a local
   dir path; workspace `exec shell.open_terminal` + `exec select.toggle_size`
   for size e2e. Combined e2e script covers both.

8. **ADR** — TerminalLauncher port at archive (mirror ADR-0044). Dir-size
   architecture already accepted in Phase 2a — No ADR for that half unless
   design diverges (it does not).

## Risks / Trade-offs

- [Platform terminal argv differs (`-e`, `--working-directory`)] → Mitigation:
  spawn with `current_dir` only; do not pass cwd as argv. Works for most
  emulators that inherit cwd.
- [No HELM_TERMINAL and no desktop terminal in CI] → Mitigation: e2e always
  sets HELM_TERMINAL to a stub script that records cwd.
- [Dir-size already shipped; “new” work is thin] → Mitigation: treat size half
  as product-loop + docs closure, not a rewrite.

## Migration Plan

Additive commands/bindings. Rollback = unbind F9 + remove command. No persisted
state.

## Open Questions

None — approvals waived.
