Task 10.1 reuses the existing Linux PTY transport from the TUI foundation change
and the favorite-places UTF-8/cell helpers. It needs Python 3.11+ and a freshly
built Linux `helm-tui`; it does not build or create another terminal harness.

```sh
python3 openspec/changes/folder-suggestions/acceptance/suggestions-tui.py \
  --binary /path/to/current/target/debug/helm-tui \
  --output /path/to/evidence/suggestions-tui
```

The three processes visit real eligible folders, restart and verify persisted
rank order, Forget through Shift+F10, assert persisted removal and inert Enter,
then recover a corrupt store and browse again. Each process uses private stores.
The runner keeps binary/runner/transport hashes, terminal cells and ANSI, before
and after TOML, and a JSON outcome. Run against the current source build; earlier
favorite-places build receipts describe an older binary and cannot prove this change.

Windows is skipped because the existing transport imports `fcntl`, `pty`, and
`termios`. Native Windows coverage comes from the Rust TestBackend and store tests.

From Windows, `suggestions-tui-wsl.sh` builds the current source as a Linux binary
in WSL (target directory on the Linux filesystem) and runs this loop:

```sh
MSYS_NO_PATHCONV=1 wsl.exe -e bash /mnt/s/Projects/helm/openspec/changes/folder-suggestions/acceptance/suggestions-tui-wsl.sh
```

Executed 2026-11-04 on WSL Ubuntu: all 14 steps passed (`tui-pty/result.json`,
`ok: true`). The first executions found two defects:

- **Product bug.** The terminal never filled its drive cache, so every visit was
  skipped as an unknown volume and nothing was learned. Like the CLI, the terminal
  now fills it once on a background thread when learning is on: at startup, or
  when Settings turns suggestions on. With learning off the cache stays cold and
  the footer keeps "Free Unknown"
  (`suggestions_tui_startup_hydrates_the_drive_cache_off_the_ui_thread`).
  The first passing run used an earlier version of this fix that always
  hydrated. The loop was repeated against the gated build: 14/14 steps,
  binary `6aab051a…` (`tui-pty/result.json`).
- **Runner bug.** A lone ESC sent right before `q` reached crossterm as Alt+q, so
  quit never happened. The runner now waits for the picker to close first. The
  in-app Esc behaviour is pinned by
  `suggestions_tui_esc_closes_picker_after_forget_and_inert_enter`.
