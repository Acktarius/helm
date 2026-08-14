# 0073. regex crate for find name patterns

- **Status**: Accepted
- **Date**: 2026-08-14
- **Related**: openspec/changes/archive/2026-08-14-find-files-power-search/, docs/tech-stack.md

## Context

The find-files power-search change brings Helm's Alt+F7 search up to the
Total Commander / Double Commander / Everything baseline. Every tool in that
class offers regular-expression name matching; Helm's quick-filter matcher
only knows case-insensitive substring and `*`/`?` globs, and there was no
regex engine anywhere in the workspace's direct dependencies.

## Decision

Add the [`regex`](https://crates.io/crates/regex) crate as a workspace
dependency (1.13 — already in the lockfile transitively, so no new version
line) used by `helm-core`'s find name matcher. Each `;`-separated pattern
part compiles once at `find.start`; an invalid pattern fails the dispatch
immediately with a typed `InvalidNameRegex` error instead of starting a
worker that finds nothing. Matching is substring-style (`is_match`) against
the original display name, with case sensitivity controlled by the existing
`match_case` flag. Regex applies to **names only** — content regex is
deferred (chunk-boundary semantics on a streamed scan are ill-defined
without unbounded overlap).

## Alternatives considered

- **No regex mode** — keeps the dependency list untouched, but leaves a
  checkbox-shaped hole every comparable tool fills; users reaching for
  Alt+F7 power search expect it.
- **Hand-rolled wildcard superset** — inventing a pattern dialect is worse
  than adopting the ecosystem-standard syntax with a maintained, fuzzed
  engine.
- **`fancy-regex`** — look-around/backreferences are unnecessary for
  filename search and cost a slower, less-audited engine; `regex`'s
  linear-time guarantee fits the P1 performance posture.

## Consequences

- `docs/tech-stack.md` gains a row; Cargo.lock gains only the helm-core
  dependency edge.
- Find name matching gets worst-case linear matching guarantees for free.
- Content regex, presets, and duplicate finding remain deferred in the
  change proposal.
