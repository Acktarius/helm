# Helm workspace refresh

Status: visual proposal, September 6, 2026. These generated images illustrate a direction; they are not screenshots of implemented features or exact layout specifications. No production frontend files were changed.

## Recommendation

Give the files the strongest visual emphasis. Use clearly separated window chrome and listing surfaces, recognizable colored icons, dark readable filenames in light mode, and brighter text in dark mode. Preserve the two equal panes, familiar shortcuts, independent cursor and selection, and dense rows.

The main improvement is hierarchy, not simply a new accent color. Keep the existing Phosphor control icons and use the themed file-icon work already underway rather than adding a second icon system.

## Visual concepts

- [Daylight workspace](daylight-workspace.png): pale chrome, nearly white listing surfaces, blue folders, restrained file-type color, cobalt selection, and brass keyboard focus.
- [Night workspace](night-workspace.png): deep ink listings, slate chrome, brighter file-type cues, and the same blue selection/brass cursor distinction.
- [Appearance settings](appearance-settings.png): existing four sections, visual theme choices, compact density and icon-size controls, and a sample listing.

The image generator's small text, file counts, sizes, progress arithmetic, row heights, and platform icons are illustrative. Implementation must derive those values from real state. The images do not replace the incumbent identity decision or establish a new default theme.

## Main window

- Group navigation and common tools in a compact toolbar; keep secondary commands available through the menu and command palette. Toolbar commands act on the focused pane.
- Make the current breadcrumb and active tab prominent. Use a thin brass focus indicator and an accessible pane label; do not rely on color alone.
- Keep selection blue and the keyboard cursor outlined in brass. Preserve both in the inactive pane with distinct, readable inactive styling.
- Concentrate file-type color in the icons. Keep filenames mostly neutral, extensions and dates quieter but readable, and numeric columns aligned with tabular numerals.
- Consolidate disk capacity into one per-pane readout. The main concept duplicates it in header and footer; the final layout should use the footer only.
- Keep filters keyboard-accessible. At narrow widths, put the filter on its own row rather than squeezing the location path.
- Show operation details and progress when a job exists; return the strip to a small idle status when the queue is empty. Preserve pause, cancellation, conflicts, failures, and recovery behavior.
- Retain legible function-key labels. Move lower-priority toolbar labels into overflow before truncating every command.

## Settings

Keep Appearance, Keymap, Tools, and General. The current categories are sufficient; better grouping and controls are the first change.

Appearance should show miniature theme previews, density and icon size as independent compact choices, and a bounded sample listing that updates immediately. Keep all currently supported theme options, including the neutral Dark theme: the three previews in the concept are a presentation study, not a proposal to remove an option. Keep stored theme IDs unchanged; Daylight is a proposed display name.

Appearance already applies changes immediately. Preserve that behavior, show saving or failure truthfully, and use Done to dismiss the dialog. Avoid applying the same persistence claim to other settings sections without checking their existing contracts. The preview copy should say “Changes apply immediately; use this sample to compare readability.”

Keymap should emphasize command names, current chords, search, and conflict messages. Tools should group editor and viewer choices by task. General should group existing preferences into short labeled sections, with confirmation choices explained beside their controls. No new preference is implied by these grouping changes.

Settings search and the live sample are proposed additions. Search is a later convenience; theme previews and compact controls can improve the current dialog without it. Preserve focus trapping, Escape dismissal, focus return, and full keyboard operation.

## Constraints for implementation

- Preserve 18/22/26px density choices and the listing virtualizer's row-height contract. Generated image geometry is not a density measurement.
- Keep row motion disabled. Any dialog or chrome transitions stay within existing motion tokens and respect reduced motion.
- Verify text contrast, focus/selection contrast, high DPI, keyboard navigation, and supported desktop window sizes. These images are not accessibility or performance evidence.
- Use system fonts and existing icons. A generated icon shape is not a replacement asset.
- The shell improvements should extend to all supported themes. Dark mode needs distinct surface levels, not uniformly lightened backgrounds.
- No core behavior or API changes are needed for basic restyling. Trace theme display names, settings behavior, and any new preferences through desktop, core, CLI, TUI, tests, and specs if implementation changes their contracts.

## Suggested implementation order

1. Appearance dialog: layout, theme previews, compact controls, and sample listing. Verify keyboard behavior and existing persistence tests.
2. Pane readability: surface roles, file-type cues, selection/cursor states, breadcrumb and footer hierarchy. Verify every theme/density combination and listing behavior.
3. Main-window chrome: toolbar grouping, filter placement, operation strip, and shortcut labels. Exercise existing desktop entry points at common laptop and desktop sizes.
4. Optional settings search and broader section reorganization, as separately scoped behavior.

Implementation should get an OpenSpec change after the direction is chosen. This proposal does not archive, supersede, or alter any in-flight implementation.

## Evidence reviewed

- `design/identity/DECISION.md`: incumbent navy/brass identity, Phosphor icons, density and motion decisions.
- Archived August 2026 screenshots in `openspec/changes/archive/2026-08-24-v2-d-implement-identity/screenshots/`: useful visual baseline, predating current desktop file tools and themed icons.
- Current working-tree `tokens.css`, `SettingsOverlay.tsx`, `AppearanceSection.tsx`, `settings.ts`, and file-type icon code: present controls and work in progress.
- `AGENTS.md` and `docs/user-guide.md`: product constraints and keyboard workflow.

No user-supplied screenshot was attached to this conversation. Exact current runtime appearance remains to be confirmed during implementation.

## Review outcome

An independent Impeccable review judged the Daylight and Appearance images suitable to ship as a visual proposal, with no blocking findings at that scope. The Night image was outside that review. Inactive-pane cursor and selected-row combinations are not illustrated and remain a required design state before implementation. The reviewer also confirmed the importance of correcting the preview copy, removing duplicate capacity information, retaining the neutral Dark option, and checking the smallest supported window with compact rows.
