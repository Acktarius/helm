## Context

`file.mkdir` is the template: name argument → active-pane path → thin queued job →
VFS mutation → queue UI. Shift+F4 needs the same for an **empty file**, without
opening an editor (ARCHITECTURE’s “and edit” waits on F4 / external editor).

`helm-cli write` already streams content (still a narrowed VFS exception). This
change adds a **queued empty create** for the TC chord and a dedicated CLI
subcommand — not a substitute for streaming write.

## Goals / Non-Goals

**Goals:**

- Empty file create via engine, command, keymap, desktop prompt, and CLI.
- Existing path fails cleanly (`ConflictPolicy::Fail`); no silent overwrite.
- Product-loop evidence via `helm-cli new-file` and binding checks.

**Non-Goals:**

- Launching an editor after create.
- Ask / Overwrite / rename-beside for create.
- Changing `helm-cli write` layering or semantics.
- Provider fast paths; TUI.

## Decisions

1. **Mkdir twin, not direct write from workspace** — keep queue visibility and P2
   parity. Alternative (sync VFS in handler) rejected.

2. **`JobRequest::CreateFile { path }`** — one plan item; execute with VFS
   `write` + finish 0 bytes (or equivalent empty publish). Collision checked like
   mkdir under Fail → item failure, path unchanged.

3. **Command id `file.create`** — `{ name }` relative to active pane cwd, same
   `NameArgs` as mkdir/rename.

4. **Desktop / workspace policy exception** — other keystroke file ops use Ask;
   `file.create` submits **`ConflictPolicy::Fail`** so an existing name never
   opens the conflict card. CLI defaults to Fail already.

5. **CLI `new-file <PATH>`** — queue/wait flags like mkdir; not named `touch`
   (avoids mtime-only semantics). Distinct from `write`.

6. **Desktop** — extend `requiresNamePrompt` / titles for `file.create`; no new
   chrome.

## Risks / Trade-offs

- [Risk] Empty create via create-or-replace `write` could clobber if collision
  check races → Mitigation: Fail policy + occupant check before write; accept
  TOCTOU class shared with mkdir; no Overwrite path in this change.
- [Risk] Users expect “create and edit” from TC muscle memory → Mitigation:
  docs state create-only; editor deferred with F4.
- [Risk] Confusing `new-file` vs `write` → Mitigation: docs; `new-file` is empty
  + queued; `write` streams stdin.

## Migration Plan

Ship behind normal release; new command/binding only. No data migration.

## Open Questions

None — create-only, Fail-on-exists, and full CLI/desktop parity locked in brainstorm.
