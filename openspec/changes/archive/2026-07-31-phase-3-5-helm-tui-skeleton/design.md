## Context

`helm-tui` is an empty binary. Desktop already owns the pattern: canonicalize root → `Workspace::new` → prepare queue dir → `Engine::open` + attach without auto-resume → `build_registry` + keymap → dispatch. The TUI must reuse that contract in-process (no Tauri IPC).

Keymap layering (`Keymap::layered`) already exists; only the terminal variant **data** is missing.

## Goals / Non-Goals

**Goals:**

- Usable dual-pane TUI: navigate, select, F5–F8 / trash / permanent delete via core.
- Terminal-safe chord alternates as data.
- Name prompt + conflict resolve without a full dialog framework.
- Prove the binary against a fixture directory (local); ssh is “run this binary over ssh,” not a new VFS.

**Non-Goals:** Full MC clone; viewer; remote providers; desktop feature parity chrome.

## Decisions

1. **Mirror desktop open/attach** in `helm-tui` (thin copy or small shared helper in-app — prefer not extracting a new crate unless duplication hurts). Queue policy: `HELM_QUEUE_DIR` / platform default; show-and-wait recovered jobs.
2. **ratatui** draw loop + **crossterm** input; headless tests use ratatui `TestBackend` / scripted key injection where feasible.
3. **Terminal variant TOML** in `helm-core` (or `helm-tui` loading via core loader) with MC-ish alternates; F3–F8/Tab/Enter/Backspace unchanged.
4. **Ask** for file ops from the TUI (parity with desktop keystroke policy); Fail remains for create if/when create exists on this base.
5. **UI modes:** Normal | NamePrompt { command } | Conflict { job_id } — exclusive input focus.

## Risks / Trade-offs

- [Risk] Duplicating ShellState logic drifts from desktop → Mitigation: keep open/attach code small and comment the shared contract; extract later if needed.
- [Risk] Terminals swallow chords → Mitigation: variant map + docs listing working chords.
- [Risk] Interactive TUI hard to e2e → Mitigation: TestBackend + engine settle tests; optional `HELM_TUI_AUTORUN` later.

## Open Questions

None — full skeleton + minimal prompts locked.
