## Why

F4 is already bound to `file.edit`, but a fresh Helm install fails unless the
user first configures `tools.editor`, `VISUAL`, or `EDITOR`. A platform fallback
makes Total Commander-style editing work immediately while preserving every
existing override.

## What Changes

- Resolve editors as `tools.editor` → `VISUAL` → `EDITOR` → supported-platform
  default.
- Use Notepad on Windows, TextEdit through `open -e` on macOS, and the desktop
  default handler through `xdg-open` on Linux.
- Carry a resolved program and fixed arguments without invoking a shell.
- Keep F4 bound to `file.edit`, Shift+F4 bound to `file.create`, and the current
  Config UI editor override.
- Update the empty-editor copy, settings contract, CLI behavior, focused docs,
  and cross-platform tests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `external-editor`: Add a supported-platform fallback after the existing
  setting and environment precedence.
- `helm-cli-ls`: Make `helm-cli edit` use the same platform fallback when no
  editor override is present.
- `settings-store`: Define an empty `tools.editor` value as automatic editor
  resolution, including the platform fallback.
- `desktop-config-ui`: Explain the automatic fallback while retaining the
  editable `tools.editor` setting.

## Impact

The change affects `helm-platform` editor resolution/launching, the core
`file.edit` path and its fake launcher tests, the CLI edit product loop, and the
desktop Tools settings copy/tests. Public command IDs, command arguments,
keymap data, and settings schema version remain unchanged. No dependency is
added.

## Decision record

This change is recorded as ADR-0083
(`docs/adr/0083-f4-editor-resolution-uses-platform-fallbacks.md`).
