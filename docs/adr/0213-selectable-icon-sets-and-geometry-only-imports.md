# 0213. Keep icon artwork separate from file data and import only geometry

- **Status**: Accepted
- **Date**: 2026-12-19
- **Area**: Desktop appearance, settings, file icons
- **Related**: [ADR-0098](0098-cache-name-derived-themed-icons-off-listing.md), [ADR-0207](0207-bounded-local-embedded-file-icons-and-noassoc-fallback.md), [selectable icon sets](../../openspec/changes/archive/2026-12-19-selectable-icon-sets/proposal.md)

## Context

A file manager needs legible small icons in dense rows and larger artwork for
tiles. Native file icons vary in resolution and users may want a different
toolbar style. Supporting imported artwork introduces a trust boundary
between a third-party file and the desktop webview.

## Decision

Keep file and toolbar choices independent and default both to Outline.
Draw the built-in sets in shared desktop SVG components. Apply only the
selected set to the current bounded listing window. Retain the deferred
platform resolver for System files and the optional allowlisted embedded
application icons. Keep native resolution off the listing path.

Import file artwork as a bounded map from known roles to SVG path geometry
in a 64-unit square. Validate each path in core and before preview. Render it
only as a path attribute. Store validated geometry in settings and discard the
source path. No scripts, markup, resource references or imported styles enter
the renderer. Missing roles fall back to Outline.

## Alternatives considered

- Whole SVG documents would require a broader content and resource policy.
- A directory of assets would introduce path resolution, missing files and
  availability checks on each startup.
- A single setting for both surfaces would prevent mixing a quiet toolbar with
  colorful file icons.

## Consequences

### Positive

Changing appearance requires no directory rescan or restart. The preview
uses the same artwork as the panes. Imported icons travel with the profile.

### Negative

Pack authors must convert their work to the supported subset of path data.
One pack is stored at a time. Both validation paths must agree on the roles
and syntax.

### Neutral

Type classification needs only entry names and kinds. Existing icon sizing,
actual image previews, native application eligibility and terminal rendering
are unchanged.

## References

- [Archived design](../../openspec/changes/archive/2026-12-19-selectable-icon-sets/design.md)
- [Settings store](../../openspec/specs/settings-store/spec.md)
- [Example pack](../examples/line-icons.json)
