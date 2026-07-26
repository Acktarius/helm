# 0006. Entry names carry exact OS bytes; display is a lossy projection

- **Status**: Accepted
- **Date**: 2026-07-26
- **Area**: helm-vfs / data safety
- **Related**: openspec/changes/archive/2026-07-26-phase-1-vfs-listing/, ADR-0005

## Context

A file manager must list and operate on **every** file that exists, including names that
are not valid UTF-8 (routine on Linux ext4; reachable on Windows via unpaired
surrogates). Phase 0 modeled names as `String`. Rendering a name requires text;
operating on a file requires the exact bytes. If those are the same value, one of the two
is wrong — and the failure mode of getting it wrong is destructive.

## Decision

Entry names are **`VfsName`, wrapping `OsString`**, holding the exact bytes the OS
returned. Every filesystem operation targets the exact `OsStr`. **Display is a separate,
cached lossy-UTF-8 projection** used only for rendering and matching. `VPath` segments are
`VfsName`s; `parse`/`display` round-trips for UTF-8 paths, and non-UTF-8 paths are built
via `from_os_path`/`push` rather than string parsing.

## Alternatives considered

- **`String` with lossy conversion** — rejected: replacement characters make distinct
  files collide, so a rename or delete can silently target the **wrong file**. That is a
  data-loss defect, not a display defect.
- **`String`, skipping non-UTF-8 entries** — rejected: a file manager that cannot see
  some of your files is worse than one that renders them imperfectly.
- **Chosen — exact bytes plus a lossy display projection.**

## Consequences

### Positive
- No operation can be aimed by a lossy name: the entire bug class is structurally
  impossible rather than merely tested against. Round-tripping is property-tested.

### Negative
- Two-and-a-half representations per name (exact bytes, cached display, cached casefold)
  cost memory in the 100k table, and **every new consumer must choose deliberately**.
  The standing rule: display is never a key — do not match, sort, or index on it.

### Neutral
- Non-UTF-8 names are hard to create on macOS (APFS enforces UTF-8) and awkward on
  Windows, so cross-platform coverage leans on `FakeVfs` with per-OS fixture
  applicability flags rather than real-disk fixtures everywhere.

## References

- Archive: `openspec/changes/archive/2026-07-26-phase-1-vfs-listing/`
- Specs: `openspec/specs/vfs-provider/`, `openspec/specs/fake-vfs-harness/`
