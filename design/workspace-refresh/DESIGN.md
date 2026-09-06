# Helm workspace refresh — concept record

## Overview

**Status: exploratory concept, September 6, 2026.** This local record describes the generated [Daylight](daylight-workspace.png), [Night](night-workspace.png), and [Appearance](appearance-settings.png) proposals. It is neither an approved identity nor an implemented design system; it does not supersede [the identity decision](../identity/DECISION.md) or production tokens.

The direction gives files the strongest emphasis while retaining two panes, dense listings, and keyboard operation. [PROPOSAL.md](PROPOSAL.md) governs this proposal's scope and implementation requirements; no exact color, spacing, or type tokens are measured from these images.

## Colors

- Daylight pairs pale window chrome with nearly white listing surfaces and dark filenames. Night pairs slate chrome with deep ink listings and brighter neutral filenames; surface levels still need runtime validation.
- Blue folders and restrained file-type colors aid recognition. Most filename text stays neutral; extensions and dates are quieter but must remain readable.
- Blue fill marks selected files. A thin brass outline marks the independent keyboard cursor; the active pane also has a brass edge and a readable label.
- Active tabs use stronger text and a blue underline. Checked theme tiles use a border and checkmark so their state is not conveyed by color alone.
- Inactive-pane selection, inactive cursor, and a cursor on a selected row are missing from the images. Resolve and verify these combinations before implementation.

## Typography

Use the existing system-font approach. Filenames, current breadcrumbs, and active tabs lead; metadata and helper copy support them. Keep numeric columns aligned with tabular numerals, and retain readable function-key labels. Generated text is illustrative, not a font or size specification.

## Layout

- Two equal panes sit below a compact navigation toolbar. Each pane groups tabs, breadcrumb/filter, column headers, listing, and footer in that order.
- Keep one capacity readout per pane, in its footer. Remove the duplicated capacity labels shown in the concepts.
- Give the path room to remain useful. At narrow widths, move the filter to its own row and move lower-priority toolbar commands into overflow.
- A shared operation strip sits above the shortcut bar. Show progress and controls for active jobs; use a small idle status when no job exists.
- Settings use a centered dialog with section navigation on the left and grouped controls on the right. The sample listing is bounded rather than a full directory.
- Preserve the established 18/22/26px row densities and virtualizer contract. These are existing product constraints, not measurements of the generated geometry.

## Elevation & Depth

Thin dividers and distinct surface tones organize the workspace. The settings concept uses a dimmed backdrop and soft shadow to separate the dialog from the files. Exact shadows, borders, and surface contrasts remain implementation choices within existing tokens.

## Shapes

The concepts favor rectangular panes and compact controls with gently rounded corners. Theme tiles have enough area to show a recognizable miniature listing. Generated corner radii and icon silhouettes are not replacement assets or specifications.

## Components

- **Toolbar:** group navigation and common file tools; commands target the focused pane. Preserve the menu, command palette, and familiar shortcuts.
- **Listings:** keep cursor and selection independent in both panes. Use existing Phosphor control icons and the themed file-icon work already underway.
- **Operations:** preserve pause, cancellation, conflicts, failures, and recovery. Progress arithmetic, counts, and file details must come from real state.
- **Settings navigation:** retain Appearance, Keymap, Tools, and General. Search is a proposed later convenience, not an existing capability established by this image.
- **Theme choices:** miniature previews show appearance before selection. Retain all supported options, including neutral Dark, which the concept omits. Keep stored theme IDs; Daylight is only a proposed display name.
- **Density and icons:** separate compact choice groups control row density and icon size independently; selected values need clear keyboard focus and accessible state.
- **Sample listing:** proposed immediate visual feedback with the copy “Changes apply immediately; use this sample to compare readability.” Appearance retains immediate application, truthful saving/failure feedback, and Done as dismissal. Other sections retain their own persistence contracts.
- **Other sections:** group keymap commands/chords and conflicts, editor/viewer tools by task, and existing general preferences with adjacent explanations. This proposes organization, not new preferences.

## Do's and Don'ts

- Do retain focus trapping, Escape dismissal, focus return, and full keyboard operation in settings.
- Do verify text and state contrast, every theme/density combination, high DPI, and the smallest supported desktop window before shipping UI.
- Do keep file rows still; any chrome or dialog transitions follow existing motion tokens and reduced-motion preferences.
- Don't treat generated counts, labels, platform icons, geometry, or progress as production evidence. The images prove neither accessibility nor performance.
- Don't promote this local proposal into product-wide authority. User choice of direction and implementation scope remain open; implementation requires an OpenSpec change.
- The independent review accepted Daylight and Appearance at proposal scope only. Night was outside that review; inactive states, capacity cleanup, complete theme choices, and preview wording remain explicit implementation requirements.
