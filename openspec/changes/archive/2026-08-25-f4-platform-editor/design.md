## Context

Helm already has one `file.edit` command shared by F4, the palette, desktop,
TUI, and `helm-cli edit`. Core resolves `tools.editor`, `VISUAL`, and `EDITOR`,
then calls an injectable `helm-platform` launcher. The unresolved case is a
typed failure, so an untouched Windows desktop does not get Total Commander’s
expected Notepad behavior.

The macOS default needs one fixed argument (`open -e`), while the current
launcher accepts only an executable path and the target file. The fallback
must therefore represent arguments without routing through a shell.

## Goals / Non-Goals

**Goals:**

- Make F4 and `helm-cli edit` work on a fresh supported-platform install.
- Preserve `tools.editor`, `VISUAL`, and `EDITOR` precedence.
- Keep process arguments separate and testable.
- Keep the existing command, keymap, settings schema, and local-file policy.

**Non-Goals:**

- Parsing shell command lines from configured editor strings.
- Adding an internal editor or materializing remote files.
- Changing `file.open_system` or the F4/Shift+F4 bindings.

## Decisions

### Resolve a typed editor command

`helm-platform::editor` will return a value containing a program plus fixed
arguments. The launcher appends the file path last. Explicit settings and
environment variables produce a command with no fixed arguments, preserving
current behavior. Platform defaults can express `open -e` safely.

The alternative was a second `launch_default` trait method. That would split
one operation into two ports and duplicate spawn/error behavior. A typed
command keeps one launch path and lets `FakeEditor` record all arguments.

### Keep existing precedence

Resolution remains `tools.editor` → `VISUAL` → `EDITOR`, with the platform
default added last. Removing environment support would break current users;
placing the platform default earlier would silently ignore their machine-wide
choice.

### Use supported-platform defaults

- Windows: `notepad.exe <file>`.
- macOS: `open -e <file>` (resolved through `PATH`, like the other platform commands).
- Linux: `xdg-open <file>`.

Linux has no universal editor executable. `xdg-open` is the portable desktop
choice after both editor environment variables have been exhausted. Other
targets keep the typed not-configured error.

### Keep settings version 1

The stored default remains an empty string. Only runtime interpretation changes
from “environment only” to “automatic resolution,” so no file migration or API
shape change is needed.

## Risks / Trade-offs

- **Linux file associations can select a viewer rather than an editor** →
  `VISUAL`, `EDITOR`, and `tools.editor` remain higher-priority, and Settings
  explains the override.
- **A selected program may be absent** → preserve the typed spawn failure and
  do not silently fall through, so configuration mistakes stay visible.
- **Configured values containing arguments remain single executable names** →
  document this as unchanged scope; adding safe command-line parsing needs a
  separate contract.
- **Platform code is hard to exercise from one host** → test pure command
  construction for all supported families and run a host-native CLI product
  test through a PATH-scoped recorder executable.

## Migration Plan

No data migration is required. Existing non-empty settings and environment
variables behave identically. Rolling back restores the prior not-configured
failure only for users relying on the new final fallback.

## Open Questions

None.
