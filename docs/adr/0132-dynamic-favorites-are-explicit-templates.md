# 0132. Dynamic favorites are explicit templates

- **Status**: Accepted
- **Date**: 2026-11-07
- **Area**: core / favorites
- **Related**: [favorite-dynamic-targets archive](../../openspec/changes/archive/2026-11-07-favorite-dynamic-targets/), [ADR-0128](0128-alias-text-resolves-to-guarded-typed-destinations-in-core.md), [ADR-0133](0133-dynamic-targets-resolve-only-on-open-or-preview.md), [ADR-0134](0134-dynamic-favorites-raise-the-store-to-v4.md)

## Context

A favorite used to name one fixed folder. Date folders, per-machine known folders, the newest matching child, and the repository of the current folder still needed manual navigation, and a copied `hotlist.toml` pointed at paths that do not exist on the other machine. Ordinary folder names already contain `{GUID}`, `%` and `$`, so scanning a saved path for those characters would turn real folders into templates.

## Decision

A favorite is dynamic only when its target is the explicit `template` or `remote_template` kind. Braces, `%`, `$` and `@` in a literal target are never interpreted, and a saved literal is never converted into a template.

One `{…}` grammar has a closed token set: local date tokens, `{home}`, `{desktop}`, `{documents}`, `{downloads}`, `{env:NAME}`, `{newest:PATTERN}` and `{repo}`. The editor and `helm-cli` may accept `%NAME%`, `$NAME` and `${NAME}` and save them as `{env:NAME}`. Unknown or misplaced tokens fail when the favorite is saved or the store loads. `@alias` expansion stays a separate grammar and is not nested inside a template. No token runs a command.

## Alternatives considered

- **Infer a template from braces or `%` in a literal path** — rejected: real folder names contain those characters, so a copied store would change meaning.
- **Keep Total Commander `%VAR%` as the stored form** — rejected: the same file would parse differently on Windows and POSIX. Native forms are input only.

## Consequences

### Positive

One store is portable. A literal path keeps the bytes the user saved.

### Negative

Users must choose the template kind. A path that merely looks like a date folder does not update itself.

### Neutral

`{newest:…}` selects a child folder. "Cursor on newest file" stays with favorite places.

## References

- [Dynamic folder targets](../../openspec/specs/dynamic-folder-targets/spec.md)
- [Hotlist store](../../openspec/specs/hotlist-store/spec.md)
