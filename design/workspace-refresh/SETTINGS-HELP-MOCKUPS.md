# Settings and Keyboard Help — mockup walkthrough

September 8, 2026. **19 proposed generated mockups, not application screenshots.**

Read [SETTINGS-HELP.md](SETTINGS-HELP.md) for behavior, keyboard interaction,
state transitions and implementation checks. [PLAN.md](PLAN.md) tracks the
follow-on. Original approved shell/settings images remain unchanged.
[Exact prompts and sources](settings-help-prompts.json) are preserved, and every
PNG embeds its prompt. These images illustrate composition, not measured CSS
geometry, verified bindings or a tested implementation.

Implementation ownership: [Settings menu tasks](../../openspec/changes/archive/2026-09-08-workspace-settings-menu-redesign/tasks.md)
cover S01–S07; [Keyboard Help tasks](../../openspec/changes/workspace-keyboard-help-redesign/tasks.md)
cover K01–K12. Menu follows shell, Help follows menu; implementation is pending.

Seven Settings popover states and twelve Help/handoff screens follow. Each image
opens separately; Night and narrow compositions are included. The narrow images
illustrate a 960×720 logical window at a generated raster scale, not a verified
1:1 capture. Hover, keyboard focus and selected state share the same structures;
S01/S02 distinguish focus from the current theme.

| ID | Screen | Image |
| --- | --- | --- |
| S01 | Settings menu | [Open](settings-menu.png) |
| S02 | Night theme and keyboard focus | [Open](settings-menu-night.png) |
| S03 | Theme saving | [Open](settings-menu-saving.png) |
| S04 | Theme save failed | [Open](settings-menu-error.png) |
| S05 | Narrow Settings menu | [Open](settings-menu-narrow.png) |
| S06 | Loading the current theme | [Open](settings-menu-loading.png) |
| S07 | Could not read the current theme | [Open](settings-menu-load-error.png) |
| K01 | Browse all commands | [Open](keyboard-help.png) |
| K02 | Browse a category | [Open](keyboard-help-category.png) |
| K03 | Search results | [Open](keyboard-help-search.png) |
| K04 | Commands without shortcuts | [Open](keyboard-help-unassigned.png) |
| K05 | No search matches | [Open](keyboard-help-empty.png) |
| K06 | Loading commands | [Open](keyboard-help-loading.png) |
| K07 | Load failure with retry | [Open](keyboard-help-error.png) |
| K08 | Empty command registry | [Open](keyboard-help-unavailable.png) |
| K09 | Command details and customization handoff | [Open](keyboard-help-details.png) |
| K10 | Night Keyboard Help | [Open](keyboard-help-night.png) |
| K11 | Narrow Keyboard Help | [Open](keyboard-help-narrow.png) |
| K12 | Customize a shortcut in Settings | [Open](keyboard-help-keymap.png) |

## S01 · Settings menu

![Settings menu](settings-menu.png)

## S02 · Night theme and keyboard focus

![Night theme and keyboard focus](settings-menu-night.png)

## S03 · Theme saving

![Theme saving](settings-menu-saving.png)

## S04 · Theme save failed

![Theme save failed](settings-menu-error.png)

## S05 · Narrow Settings menu

This 4:3 composition shows the smaller toolbar and a readable popover. Incidental
background simplifications omit the activity/shortcut bands and alter selection
fill; those are not proposed shell changes. Preserve their existing behavior,
approved selected/cursor styling and capacity footer when implementing.

![Narrow Settings menu](settings-menu-narrow.png)

## S06 · Loading the current theme

![Loading the current theme](settings-menu-loading.png)

## S07 · Could not read the current theme

![Could not read the current theme](settings-menu-load-error.png)

## K01 · Browse all commands

![Browse all commands](keyboard-help.png)

## K02 · Browse a category

![Browse a category](keyboard-help-category.png)

## K03 · Search results

![Search results](keyboard-help-search.png)

## K04 · Commands without shortcuts

![Commands without shortcuts](keyboard-help-unassigned.png)

## K05 · No search matches

![No search matches](keyboard-help-empty.png)

## K06 · Loading commands

![Loading commands](keyboard-help-loading.png)

## K07 · Load failure with retry

![Load failure with retry](keyboard-help-error.png)

## K08 · Empty command registry

![Empty command registry](keyboard-help-unavailable.png)

## K09 · Command details and customization handoff

![Command details and customization handoff](keyboard-help-details.png)

## K10 · Night Keyboard Help

![Night Keyboard Help](keyboard-help-night.png)

## K11 · Narrow Keyboard Help

![Narrow Keyboard Help](keyboard-help-narrow.png)

## K12 · Customize a shortcut in Settings

![Customize a shortcut in Settings](keyboard-help-keymap.png)
