## Why

New Windows users coming from Explorer or Total Commander recognize files by the icons Windows shows for them. Helm can already show those icons, but starts with its own Outline set. Measured before the switch, the System set also had three faults: icons were shrunk from 32 px and looked blurred, one unreachable shortcut could hold back every other icon, and types Windows does not answer for fell back to single-color drawings. Some of those types, such as EPUB with Calibre, do have a registered icon that Total Commander shows.

## What Changes

- New profiles on Windows start with System file icons. Existing profiles and other platforms are unchanged.
- Panes request icons at the pixel size they display.
- Shortcut lookups no longer share a lock with type lookups.
- When Windows answers with the blank page, Helm uses an icon registered by an installed program.
- Rows without a system icon show the colored Outline artwork.

## Capabilities

### Modified Capabilities

- `settings-store`: platform default for `ui.file_icon_set`
- `desktop-theming`: starting icon set and fallback artwork
- `file-panel`: requested icon size and fallback artwork
- `file-type-icons`: exact size, registered program icons, independent shortcut lookups

## Impact

`helm-platform`, `helm-core` settings, the desktop panes and icon preview, CLI default output, user documentation. No API or schema change, no new dependency, no listing work.

## Decision record

This change is recorded as ADR-0220 (docs/adr/0220-windows-file-icons-by-default.md).
