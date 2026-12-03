## Context

See proposal.md for why. Relevant current state:

- `helm-platform::terminal` already has the port pattern this change copies: a
  `TerminalLauncher` trait, the `OsTerminalLauncher` production implementation, a
  `FakeTerminal` that records calls, and resolution that falls back from an env
  variable to a platform default. `Workspace::open_terminal` maps
  `VfsProvider::to_os_path` → `Unsupported` to a typed refusal. The dock reuses
  that exact rule.
- Editor resolution follows setting → env → default (`[tools] editor`,
  `external-editor` spec). Shell resolution follows the same order.
- The wire contract is Command / Query / Event in `crates/helm-api/src/lib.rs`.
  Events are invalidation-shaped (`JobUpdated { job, generation }`,
  `SpaceUsageChanged { generation }`), and consumers re-query bounded windows.
- The desktop grid is `toolbar, panes, activity, statusbar, fn-bar`
  (`apps/helm-desktop/frontend/src/styles/base.css`), with tests guarding the
  minimum window and focus order.
- `helm-platform` already depends on `windows-sys` with
  `Win32_System_JobObjects`, and on `libc`.
- Known-false KF5 (copy-engine event throttle): coalescing by "touch since
  last mark" dropped terminal-state notifications. KF11 (TUI PTY): decoding
  each chunk on its own corrupted characters split across reads. Both apply
  here directly.

## Goals / Non-Goals

**Goals:**
- Core-owned semantics, the same for desktop, TUI and CLI. Frontends own only
  the text buffer, caret and rendering.
- A run never blocks the workspace thread. Its output is bounded in memory and
  on the wire.
- Every spawn goes through an injectable port, so all core logic is tested with
  a Fake. One real-shell test proves quoting and process-tree stop per platform.

**Non-Goals:**
- PTY and terminal emulation, ANSI color rendering (escape sequences are
  stripped from captured lines), stdin to running commands, and a persistent
  shell session or environment carried between runs.
- Running dock commands as operation-queue jobs. They are not file operations
  and are not undoable.
- `cd @alias`, inserting the marked selection or the other pane's folder, and
  PATH-executable completion. These are deferred and can be added later
  without changing this contract.

## Decisions

**D1 — New `ShellRunner` port in `helm-platform`, separate from
`TerminalLauncher`.** The port has `spawn(shell, grammar, line, cwd) -> RunHandle`.
The handle yields byte chunks tagged stdout or stderr, reports the exit status,
and can `stop()`. The production implementation spawns with piped
stdout/stderr, null stdin, and `current_dir`. On Windows it assigns the child to
a Job Object, without kill-on-close, and `stop` calls `TerminateJobObject`. On
POSIX it calls `setpgid(0,0)` in `pre_exec`, and `stop` sends `killpg`
(SIGTERM, then SIGKILL after 2 s). `FakeShellRunner` scripts chunks, exit codes
and spawn failures, and records `(shell, line, cwd)`.
*Alternative:* extend `TerminalLauncher`. Rejected because launch-and-forget
and capture-and-stop have different lifecycles, and one trait would make every
Fake carry both.

**D2 — Invocation per grammar.** PowerShell: `-NoProfile -NonInteractive
-Command <line>`, with `[Console]::OutputEncoding=[Text.Encoding]::UTF8;`
prepended so non-ASCII output arrives as UTF-8. cmd: on Windows the raw command
line is set to `/D /S /C "<line>"` (Rust `CommandExt::raw_arg`, so cmd sees the
user's quoting unchanged), after `chcp 65001>nul &`. POSIX: `-c <line>`. Each
of these is a tested pure function: line → argv/raw. *Alternative:* the OEM code
page with `MultiByteToWideChar` decoding. Rejected because it depends on the
system locale and breaks for UTF-8 tools.

**D3 — Run state lives in a core `CmdlineRuns` table owned by the workspace.**
The table holds 5 runs. Each run has a ring buffer (1,000 lines / 64 KiB), a
stateful incremental UTF-8 decoder per stream (it carries an incomplete tail
across chunks, per KF11), a line splitter that handles `\r\n` and lone `\r`
progress updates (a bare `\r` overwrites the current line), and ANSI CSI/OSC
stripping that is also stateful across chunks. A pump thread per run drains the
handle and posts batched updates to the workspace via the same channel pattern
that job progress uses. The workspace thread never blocks on a pipe.

**D4 — Event coalescing that cannot drop a terminal state.** Output updates are
coalesced to at most one `CmdlineRunUpdated` per run per 100 ms. Any state
transition bumps the generation and is emitted immediately, independent of the
coalescing timer. A test drives "output and exit in the same interval" with the
stepped test clock (the KF5 lesson).

**D5 — Classification and destructive matching are pure functions on a
tokenizer that understands the grammar's quoting.** It handles enough quoting to
split words and find `&&`, `||`, `;`, `|`, `&`. `cd` counts as standalone only
when the whole line is `cd` plus one argument (quoted or bare) with no
separators. Destructive matching runs on every simple command in a compound
line, so `ls && rm -rf x` still asks. The list is fixed data in core (not a
setting) because a configurable list invites "remove the annoying one".

**D6 — History store** is a new JSON file `cmdline_history.json` beside
`settings.toml`. It uses the existing `atomic_file` write and `store_lock`
patterns (as the suggestions store does), with a schema version field. Each
writer reads the latest file under the lock before applying its changes.
Malformed files yield an empty history and a typed warning. A successful record
can replace the bad file. Storage failures keep bounded records and exit
updates in memory and give the history query a separate storage warning.
Reopening history or making another public history change retries those
updates. Forget and clear apply to the merged history and commit together with
any pending records. On failure the view stays intact and the caller can retry.

**D7 — Drafts stay in the frontends.** A draft is unsent text with a caret, and
desktop and TUI edit text differently. Core provides the parts that must agree:
classification preview (for the mode chip), insert text, completion and history.
A `dock_state(pane)` query returns the prompt, the local flag and the shell, so
both frontends show the same chip.

**D8 — `cmdline.run_in_terminal`** passes the program and arguments to a new
`TerminalLauncher::launch_with_command(program, cwd, shell_argv)` that keeps the
terminal open after the command ends (`wt.exe -d <cwd> <shell> -NoExit
-Command <line>`, and `cmd /K` / `<shell> -c '<line>; exec <shell>'` on POSIX).
For an unrecognised `HELM_TERMINAL` it falls back to opening the terminal at the
folder and reports that the line was not passed through, as a typed partial
outcome. *Alternative:* skip it and rely on F9. Rejected because handing off
interactive programs is the main way to avoid the PTY non-goal.

**D9 — Process lifetime.** Exiting Helm does not kill running commands (no
kill-on-close), so a GUI program started from the dock keeps running. Their
output stops being captured. This is documented in the user guide.

**D10 — Desktop layout.** The new grid row is `auto`, about 30 px, placed
between `activity` and `statusbar`. When `[ui] command_dock` is false the row
takes no track when idle. A `cmdline.*` UI entry command reveals the editor,
and compact run controls keep Stop and unread results reachable when the editor
is hidden. The drawer and
popovers are absolutely positioned overlays anchored to the dock, so pane
height never jumps when output arrives. The minimum-window test baseline is
updated deliberately.

## Risks / Trade-offs

- [cmd.exe quoting is notoriously irregular] → The tests are a round-trip test
  per grammar through the real shell's echo with a hostile name corpus (spaces,
  `'`, `"`, `&`, `%`, `^`, `!`, `$`, parentheses, a leading `-`, Unicode). On
  cmd, `!` is safe because delayed expansion is off by default (`/V` is not
  passed).
- [Destructive pattern list misses something or over-matches] → It is a
  usability guard, not a security boundary, and the user guide says so. A
  corpus test lists the lines that must match and the lines that must not
  (`rm file`, `git reset --soft`, `echo rm -rf`, the last inside quotes).
- [Ring buffer and pump thread per run leak on a hung child] → At most 5 runs
  are retained. Evicting a still-running run is refused: the 6th submit while 5
  are running fails with a typed too-many-runs error.
- [PowerShell startup latency of about 300–600 ms] → The mode chip shows
  "starting…". `-NoProfile` avoids profile cost. Users who prefer speed can set
  `cmd.exe`.
- [Dock row reduces pane height by about 30 px] → It can be hidden with
  `[ui] command_dock`, and the focus chord still works.

## Migration Plan

Additive only. Old settings files load unchanged, and the history file is
created on first record. Rollback means removing the row and commands. The
`vanilla-tc` Ctrl+P change only affects users of that preset, and
`docs/tc-migration.md` records it.

## Open Questions

- Should the run drawer render ANSI colors later? Stripping now keeps the
  contract simple. Adding color later is a frontend change on the same output
  window with an extra span field.
