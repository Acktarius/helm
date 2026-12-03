# Changing Helm settings for a person: guide for LLM agents

Audience: an LLM agent (Claude, Codex, Cursor, Gemini or any other) asked by a person to
set up or change Helm for them. Developers adding settings keep this guide current; see
[settings-ux.md](settings-ux.md) rule 12.

## Ground rules

1. **Use `helm-cli`, not a text editor.** It validates every value with the same code
   the desktop uses. Edit a file by hand only when no command exists, and then run the
   matching check command afterwards.
2. **Preview, then confirm, then write.** Use `--dry-run` or a `preview` command where
   one exists, show the person what will change in plain words, and write only after
   they agree. One small change at a time is easier to undo than a batch.
3. **Ask before anything risky.** Get an explicit yes before you: turn off a delete or
   trash confirmation, enable anything that moves or deletes files on its own, schedule
   unattended work, or change where Helm stores data. Never weaken a safety setting
   just to make a task easier.
4. **Never handle secrets.** Passwords and keys stay in the OS keychain. Helm commands
   take no password arguments; do not put secrets in any Helm file.
5. **Explain in the person's words.** Say "Rows get taller" rather than
   `ui.density=comfortable`. Use the vocabulary in [settings-ux.md](settings-ux.md).
6. **Verify after writing.** Read the setting back (`helm-cli settings`, `keymap
   resolve`, `--json` output) and tell the person what is now in effect and when it
   applies (some settings apply only to new tabs or after a restart).
7. **Leave a way back.** Tell the person how to undo the change: the reverse command,
   `keymap reset`, or Settings → the section → *Reset to default*.

## Where Helm keeps its files

Helm's data directory:

| OS | Path |
| -- | ---- |
| Windows | `%LOCALAPPDATA%\helm` |
| macOS | `~/Library/Application Support/helm` |
| Linux | `$XDG_DATA_HOME/helm`, or `~/.local/share/helm` |

| File | Holds | Change it with |
| ---- | ----- | -------------- |
| `settings.toml` | Theme, density, icon size, sorting, viewer, confirmations, navigation, privacy | `helm-cli settings set <FIELD> <VALUE>` |
| `keymap.toml` | Key binding overrides on top of the preset | `helm-cli keymap set/unset/reset/preset` |
| `hotlist.toml` | Favorites, pairs, groups | Desktop Favorites, `helm-cli hotlist import/export` |
| `connections.toml` | Saved remote connections (no passwords) | `helm-cli connections save/delete` |
| `<project>/.helm/places.toml` | Project places, committed with the project | Edit, then `helm-cli project-places check <file>` |
| `session.toml` | Open panes and tabs | Do not edit; Helm writes it |

Every store command accepts `--store PATH` (or `--settings-store`, `--keymap-store`,
`--hotlist-store`), so you can try a change on a copy first.

## Common requests

| The person says | Do |
| --------------- | -- |
| "Make it dark / light" | `helm-cli settings set ui.theme night-helm` (or `light`, `dark`, `system`) |
| "Rows are too small" | `helm-cli settings set ui.density comfortable`, and maybe `ui.icon_size large` |
| "Show hidden files" | `helm-cli settings set panel.show_hidden true` (new tabs; `Ctrl+H` toggles the current one) |
| "Sort by newest first" | `settings set panel.sort_key mtime` and `settings set panel.sort_direction desc` |
| "Open files in VS Code" | `helm-cli settings set tools.editor code` (one executable, no shell syntax) |
| "Make Ctrl+F do what it does in Total Commander" | `helm-cli keymap preset vanilla-tc` |
| "Bind a key to a command" | `keymap preview <CHORD> <COMMAND>` to see what it displaces, confirm, then `keymap set` |
| "Undo my key changes" | `helm-cli keymap reset` (all) or `keymap reset --chord <CHORD>` |
| "Stop asking before deleting" | Explain the risk first. Only on an explicit yes: `settings set safety.confirm_permanent_delete false` |
| "Don't remember my searches" | `helm-cli settings set find.record_recent_searches false` (clears the history) |
| "Show my Git changes" | `helm-cli settings set vcs.git true`, then the person opens **Git Changes** from the toolbar **Tools** menu (Version control). Refused with `Git is unavailable` when Git is not installed: say so and suggest installing Git and restarting Helm. Undo with `vcs.git false` |

The full list of fields, values and defaults is in [running-helm.md](running-helm.md)
§ Settings fields.

## Known gaps

- `helm-cli settings` prints text, not JSON, and has no dry run yet; read values back
  after each change.
- `safety.confirm_trash` cannot be set from the CLI yet; ask the person to use
  Settings → General.

## Managed folders (planned)

When the [managed folders](managed-folders-plan.md) feature ships, use
`helm-cli managed config …` to add or change managed locations, types and tools, always
with `--dry-run` first, and `helm-cli managed describe --json` to read what each setting
means. Leave automatic cleanup, scheduling and permanent deletion off unless the person
explicitly asks for them after you have explained what they do.
