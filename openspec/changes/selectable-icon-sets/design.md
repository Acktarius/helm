## Context

The toolbar has common glyphs. File rows resolve native images asynchronously while large tiles draw type sheets.

## Goals / Non-Goals

Choose artwork without changing listing data, density, key bindings or TUI rendering. Preserve thumbnails, symlinks and existing platform restrictions.

## Decisions

Persist typed choices independently in the existing settings store. Default both to Outline. System toolbar retains the existing Phosphor artwork. Use the existing native resolver for System files and optional local application icons. Share original SVG artwork across previews and layouts. Import one version-independent map of file roles to static SVG path data, validating a small geometry grammar and size limits. Store the map with settings so reopening never needs the source file.

## Risks / Trade-offs

Imported packs intentionally support a subset of SVG. No external resources, scripts or markup are accepted. Missing roles fall back to Outline.
