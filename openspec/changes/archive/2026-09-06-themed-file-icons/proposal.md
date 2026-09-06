## Why

Helm's panes look bleak next to Total Commander's. TC's colour does not come from
tinted text — it comes from the icons, which are the system's own per-type icons,
in colour, at a size you can actually read. Helm currently draws eight monochrome
Phosphor outlines (`text`, `code`, `image`, `audio`, `video`, `archive`, `pdf`,
`table`) in `currentColor`, so every row is the same colour as every other row and
a `.zip` looks much like a `.jpg` at a glance. Icons are also small and their size
is not adjustable: `ui.density` sets row height (Compact 18px / Default 22px /
Comfortable 26px), but nothing lets a user say "bigger icons".

The system already has the answer on every platform Helm targets, and it can be
reached *without* the per-file storage work ADR-0096 rightly refused: a file's
type can be guessed from its **name alone**, and the icon theme is then a cached
lookup keyed by that type, not by that file. One lookup serves every `.zip` in a
directory of ten thousand.

## What Changes

- File rows show the **system icon theme's** icon for the file's type, in colour,
  instead of a monochrome bundled glyph.
- The type is derived from the filename only — no filesystem read, no per-file
  native probe, no thumbnail. Resolution stays on the existing deferred, bounded,
  visible-window scheduler and remains keyed by distinct type, so a large
  directory costs the same as a small one with the same variety.
- The bundled Phosphor artwork stays as the fallback for any type the theme
  cannot answer, and for platforms or environments with no usable theme. Rows
  still get an immediate generic icon before any enrichment arrives.
- A new `ui.icon_size` setting controls icon size **independently of**
  `ui.density`, so compact rows with large icons (or the reverse) are possible.
  It is exposed in the Config UI and through `helm-cli settings`, and drives the
  existing `--row-icon` CSS token.
- **ADR-0096 is amended on one narrow point.** It currently rejects "per-file
  native icon lookup" and states that bundled icons identify file types rather
  than the user's associated application. Per-file lookup and thumbnails stay
  rejected; a **per-type, cached, name-derived** icon-theme lookup off the
  listing path becomes allowed, and the reasoning is recorded rather than
  contradicted silently.

## Capabilities

### New Capabilities

- `file-type-icons`: Resolving a themed icon for a file type derived from a
  filename, behind an injectable platform service — bounded, cached per type,
  free of filesystem access to the files themselves, with an explicit
  "no themed icon" answer and a per-platform availability report.

### Modified Capabilities

- `file-panel`: the deferred file-type icon requirement changes source — themed
  system icons with bundled artwork as fallback — while keeping every existing
  bound: names-only resolution, coalesced duplicate types, bounded cache and
  scheduled work, stale deliveries ignored, and no row-height change.
- `settings-store`: adds `ui.icon_size` with a documented default and range,
  persisted and validated like the existing `ui.density`.
- `desktop-config-ui`: the new icon-size control appears in settings with the
  same accessibility and live-apply behaviour as the existing appearance
  controls.
- `shell-acceptance`: synchronize the existing probe writes with the scroll
  phase so startup timing cannot put the harness's own watcher work into idle
  query sampling. Keep every performance threshold and sampling parameter;
  exclude startup events from scroll/event-phase proof.

## Impact

`helm-platform` (new icon-resolution service with Linux/Windows/macOS adapters
and a fake), `helm-core` (the `ui.icon_size` setting and its validation),
`helm-api` (additive setting field — a deliberate schema snapshot change), the
desktop shell (icon delivery into the webview, the size token, the settings
control), `helm-cli settings`, the TUI's compilation against shared settings
types, `docs/adr/` (an ADR amending 0096), and user/developer documentation.

No new third-party dependency: Linux uses the GIO/GTK icon APIs already present,
Windows the `windows` crate already used for the drag work, macOS the existing
AppKit/objc2 stack.

Two things to carry honestly. Themed icons make Helm's appearance depend on the
user's installed icon theme, which is correct on Linux but means Windows and
macOS draw from a different source and will not look identical — that is the
point, not a defect, and the docs should say so. And as with every native adapter
shipped so far, only Linux/X11 can be runtime-verified on the current development
host; Windows and macOS resolution will compile and be unit-tested without
runtime proof.

## Cache clarification — 2026-09-06

Bounded storage and continued browsing take precedence over the original literal
once-per-session wording. Concurrent requests share one delivery; resident types
reuse it across panes; evicted types may load again. Frontend byte limits cover
the shared delivery cache, per-pane cache, and visible artwork separately, so
retaining a pane reference cannot bypass the shared-cache limit. This correction
is explicit in the design and capability delta.

## Decision record

This change is recorded as ADR-0098 (docs/adr/0098-cache-name-derived-themed-icons-off-listing.md), which amends ADR-0096 on the single narrow point of cached, name-derived per-type icon-theme lookup off the listing path.
