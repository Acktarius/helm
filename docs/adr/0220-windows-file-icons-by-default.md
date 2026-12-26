# 0220. Start new Windows profiles with the system's file icons

- **Status**: Accepted
- **Date**: 2026-12-26
- **Area**: Desktop appearance, platform, settings
- **Related**: [ADR-0098](0098-cache-name-derived-themed-icons-off-listing.md), [ADR-0207](0207-bounded-local-embedded-file-icons-and-noassoc-fallback.md), [ADR-0213](0213-selectable-icon-sets-and-geometry-only-imports.md)

## Context

ADR-0213 made Outline the default file icon set everywhere. Windows users know
their files by the icons Explorer and Total Commander show. Helm's System set
shows the same icons without slowing the listing, but it shrank 32 px icons into
16 px rows, let one unreachable shortcut delay all other icons, and missed icons
that Total Commander finds, such as Calibre's for EPUB.

## Decision

- A new profile on Windows starts with System file icons. This amends the
  default in ADR-0213. The toolbar and other platforms keep Outline.
- A settings file without the key still loads as Outline, so an upgrade never
  changes what a user sees.
- Panes ask for the physical pixels a row covers, and caches are keyed by size.
- Shortcut lookups use their own lock, separate from type lookups.
- When the shell answers with the blank page, use an icon registered for the
  extension by an installed program. This narrows ADR-0207, which rejected
  reading the registry to *detect* unassociated types. The shell still decides
  that. The registry is read only after it has no icon to give.
- Rows without a system icon show the Outline artwork instead of the
  single-color category marks from ADR-0207.

## Alternatives considered

- **Keep System opt-in** leaves new users with unfamiliar icons although the
  familiar ones cost nothing in listing time.
- **Switch existing profiles too** would override people who kept Outline on
  purpose. The saved file cannot tell them apart from the rest.
- **Read associations from the registry first**, as some file managers do,
  would disagree with Explorer whenever the user chose another default app.

## Consequences

### Positive

Files look the same as in Explorer from the first start, and small icons are as
sharp as Windows draws them.

Opening a folder of 28 file types in a debug build on a busy PC showed its rows
after 0.2 to 0.4 s with either set. The first time, System icons replaced the
Outline ones within 1.0 to 2.2 s. The next folder with the same types had its
icons as soon as its rows appeared.

### Negative

The first folder with new file types briefly shows Outline icons before the
system's arrive. System icons do not adapt to dark themes. Special folders,
drives, the folder tree, tiles and cloud badges still differ from Explorer.

### Neutral

A profile moved to another platform carries its saved choice with it.

## References

- [Archived change](../../openspec/changes/archive/2026-12-26-windows-icons-by-default/proposal.md)
