## Context

`SHGetFileInfoW` offers a small and a large icon. Panes asked for 48 px, received the large one and let the webview shrink it. Listing never waits for icons, and that stays true.

## Decisions

- **Default in core, keyed by a `helm-platform` constant.** Only a missing settings file yields `system`. A file without the key loads as `outline`. Saving writes every key, so the choice is explicit from then on.
- **Size from the frontend.** Panes pass icon size times device pixel ratio. Caches are keyed by size. A late answer for an old size is dropped.
- **Second lock for shortcuts.** The shared lock protects first use of the shell's image list. Shortcut lookups initialize that list under it, release it, then use a lock of their own.
- **Registered icons only after the blank page.** The shell's answer wins whenever it has one, so Helm agrees with Explorer. The registry is read only for types the shell cannot answer.
- **Outline as the fallback.** One coloured style replaces the single-color glyphs in file rows.

## Risks / Trade-offs

- On monitors with different scales the shell's small icon follows the system scale, so a second monitor may scale one.
- A profile moved from Windows to another platform carries `system` and uses that platform's icons.
- An existing user who never saved any setting has no settings file and counts as new.
