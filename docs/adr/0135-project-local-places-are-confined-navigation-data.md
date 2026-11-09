# 0135. Project-local places are confined navigation data

- **Status**: Accepted
- **Date**: 2026-11-08
- **Area**: Folder navigation, VFS and shared frontend contracts
- **Related**: [Project places archive](../../openspec/changes/archive/2026-11-08-project-places/proposal.md), [ADR-0120](0120-core-owns-bounded-folder-navigation-and-captured-intents.md), [ADR-0127](0127-place-activations-are-captured-two-phase-and-undoable.md)

## Context

Teams share repository shortcuts while personal favorites remain individually
owned. A checked-in file can change without the reader's approval, so it must
not acquire the commands, expansions, presets or connection behavior of personal
favorites. Discovery must also preserve Helm's bounded queries and headless core.

## Decision

Treat `.helm/places.toml` as untrusted, read-only navigation data. Accept only the
strict version-1 schema: labels, literal relative targets and optional groups.
Validate the entire file or expose zero entries with bounded diagnostics. Keep
the same target rules on every platform, including portable-name restrictions.

Reject escape syntax instead of normalizing it. Append accepted segments to the
logical project root without expansion, canonicalization or case folding. A
whole target `.` means that root. Before activation, re-resolve the captured
entry and probe components below the root without following links; refuse a
symlink, junction or non-directory with a typed error before changing navigation.
The root may be a directory link the user chose through ordinary navigation.

Keep strict metadata and bounded no-follow regular-file reads separate from
ordinary provider operations. Unsupported providers fail closed. Ordinary
listing and metadata retain their existing link-target hints. Both production
providers and FakeVfs implement the explicit capabilities rather than disguising
a following probe as a strict result.

Use only the nearest local project. Invalid nearest data remains visible as
diagnostics and never falls back to an ancestor. Do not merge nested files.
Discover after folder changes, off the workspace lock, within fixed depth,
operation, byte, worker and deadline bounds. Keep the bounded cache session-only;
picker opening and search read it without provider I/O. Watches, reload, settings
changes and navigation revalidation supply invalidation.

Own these rules in core and expose shared typed queries, commands and receipts
to CLI, desktop and TUI. Frontends render observations and captured actions;
they do not discover files independently. Add to favorites writes only the
personal store, and the returned favorite is independent of its project file.
No project trust prompt or persistent trust store is introduced. The typed
`navigation.project_places` setting is the off switch; explicit CLI list/check
still act on the path the user names.

## Alternatives considered

- **Expand or normalize targets**: rejected because aliases, environment values,
  platform interpretation and link-sensitive `..` undermine a shared literal
  path contract. Those richer behaviors belong to personal favorites.
- **Canonicalize then compare prefixes**: rejected because logical paths are
  identities and canonicalization may traverse links or contact remote targets.
- **Merge ancestors or skip an invalid nearest file**: rejected because ordering
  and provenance become harder to explain and a malformed nested file silently
  changes the offered project.
- **Discover when opening the picker**: rejected because it adds disk work to
  the warm query path. Recursive ancestor watches also add unbounded handle cost.
- **Change ordinary reads/metadata**: rejected because existing consumers rely
  on their following semantics. Optional strict capabilities preserve that seam.

## Consequences

### Positive

One checked-in file behaves consistently for teammates and across frontends.
Shared input cannot specify executable actions or expansion. Typed provenance,
refusals and captured navigation preserve the existing headless product loop.
Bounded counters can verify work independently of host timing.

### Negative

Portable-name and link restrictions reject some otherwise navigable folders.
Nearest wins requires nested projects to declare their own shortcuts. Component
probes sample nodes; they do not lock against concurrent local replacement.
Worker deadlines limit admission and publication, not cancellation of a stuck
operating-system call. Bounded work alone does not guarantee timing goals: the
recorded debug/VM goal misses remain debt, without changing P1 gates.

### Neutral

Helm does not author or migrate project files. The cache is not persisted, and
disabling the feature requires no project-data cleanup. Remote, archive and
network-classified discovery remain outside this version's contract.

## References

- [Archived design and alternatives](../../openspec/changes/archive/2026-11-08-project-places/design.md)
- [Project places specification](../../openspec/specs/project-places/spec.md)
- [Strict provider contract](../../openspec/specs/local-provider/spec.md)
- [Execution evidence and platform limits](../../design/workspace-refresh/evidence/project-places/README.md)
- [Measurements and unchanged timing goals](../../design/workspace-refresh/evidence/project-places/measurements/README.md)
