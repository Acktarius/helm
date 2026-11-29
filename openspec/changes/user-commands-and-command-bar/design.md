## Context

See `proposal.md` — Why and `docs/roadmap.md` R7. Helm already uses shell-free argv parsing for F4 external editors (`parse_editor_command` in `helm-platform`), an injectable `TerminalLauncher` port (ADR-0046), validated parameterized keybindings (ADR-0125), and one global toolbar strip (ADR-0101). User commands and the optional command bar extend these exact seams without introducing shell injection or cluttering default chrome.

## Goals / Non-Goals

**Goals:**
- Make filenames with spaces, quotes, `&`, `|`, `;`, `$()`, or Unicode 100% safe when passed to user commands via structured argv substitution.
- Keep user commands strictly user-owned (stored in Helm's user config dir; NEVER loaded automatically from repository/project files like `.helm/places.toml`, preserving ADR-0135's zero-command-execution guarantee for project places).
- Keep the bottom command bar opt-in so Helm's clean default layout is undisturbed until a TC user turns it on.

**Non-Goals:**
- Loading or executing commands from `.helm/places.toml` or any untrusted repository file (explicit security boundary).
- Embedding a full interactive PTY/terminal emulator inside the bottom command bar (`F9` / terminal mode opens the user's real terminal; capture mode shows bounded stdout/stderr output).
- Scripting/plugin APIs inside Helm core (tracked separately under roadmap R14).

## Decisions

1. **Structured argv expansion, never string-interpolated shell commands.**
   - *Rationale:* Each entry in `commands.toml` provides `program = "git"` and `args = ["diff", "{cursor_path}"]`. `{selected_paths}` splices one OS path per argv element; `{selected_list_file}` writes a private temp UTF-8 file (one path per line) and passes its path as a single argument (TC's `%L`). Because no shell parses the expanded arguments, hostile filenames cannot inject commands. If a user genuinely wants a shell, they explicitly configure `program = "pwsh"` + `args = ["-Command", "..."]` in their own config, making shell invocation explicit and reviewable.

2. **Local-only path guard for OS-path placeholders.**
   - *Rationale:* Placeholders like `{active_dir}`, `{cursor_path}`, and `{selected_paths}` require `VfsProvider::to_os_path`. Invoking a command requiring OS paths while on an SFTP or archive mount fails before spawning with a clear typed error naming the non-local target.

3. **Bounded output capture mode.**
   - *Rationale:* For `mode = "capture"`, Helm reads stdout/stderr up to a bounded cap (e.g., 1 MiB) with timeout and cancellation support, returning exit code + bounded output text via `Query` / event so quick tools (`exiftool`, `file`, `git status`) display results cleanly without spawning a transient terminal window.

4. **Scoped `Ctrl+Enter` / `Ctrl+Shift+Enter` semantics.**
   - *Rationale:* When `ui.command_bar_visible` is `true` and focus is in a file pane, `Ctrl+Enter` appends the quoted cursor filename to the command bar input (and `Ctrl+Shift+Enter` appends the full OS path) without leaving the pane, matching TC muscle memory. Inside the Favorites picker dialog, existing local dialog chords remain untouched.

## Risks / Trade-offs

- [User configures a destructive command like `rm -rf {selected_paths}` and hits a hotkey by accident] → Support `confirm = true` per user command (showing exact resolved program + argument count before executing) and reject running user commands from untrusted repo files.
- [Pinned toolbar strip could bloat the single global toolbar (ADR-0101)] → Cap pinned user-action buttons cleanly or overflow them into a compact dropdown menu so the global strip stays single-row and calm.
