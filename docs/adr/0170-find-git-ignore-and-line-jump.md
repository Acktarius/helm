# 0170. Delegate Find ignore rules to installed Git and resolve hit jumps in core

- **Status**: Accepted
- **Date**: 2026-12-05
- **Area**: Find (`helm-vcs`, `helm-core`, `helm-platform`, `helm-api`, Desktop, TUI, CLI)
- **Related**: openspec/changes/archive/2026-12-05-find-ignore-rules-and-line-jump/, ADR-0162, ADR-0169

## Context

Developers searching a source tree with Find wade through `target/`, `node_modules/`, and other Git-ignored build output, and content hits previously identified only the file path rather than the matching line. Re-implementing Git's ignore semantics in-process (nested `.gitignore`, negation rules, `.git/info/exclude`, `core.excludesFile`, and tracked files matching ignore patterns) risks subtle divergence from the repository's actual rules, while letting frontends open hits via lossy display paths or shell-parsed editor strings introduces cross-platform correctness and quoting bugs.

## Decision

1. **Installed Git owns ignore decisions in Find.** An opt-in `skip_git_ignored` criterion (default `false`, gated on `[vcs] git = true` and installed Git) opens one persistent `git check-ignore -v -n --stdin -z` session per local worktree (`helm_vcs::IgnoreQuery`) with `GIT_FLUSH=1` and a 30-second per-reply idle timeout. The Find walk queries each directory's entries and prunes ignored directories before `VfsProvider::list` is called, counting skipped entries separately from manual exclusions and reporting roots outside local Git worktrees explicitly in coverage.
2. **Core owns hit resolution and line positioning.** Content scanning records the 1-based line and UTF-8 scalar column of the first match (across chunk boundaries, CRLF, UTF-8 BOM, and archive members). `view.open` and `file.edit` accept additive `(find_session, find_hit)` identifiers so Desktop and TUI never round-trip lossy `hit.path` display strings; core resolves the exact `VPath`, mounts and rolls back archive chains on demand, defaults line-targeted opens to raw source text (suppressing rich Markdown/CSV rendering so line numbers align), and refuses archive edits with typed `EditorPathUnsupported`.
3. **External editor line arguments are typed argv templates.** `[tools] editor_line_args` stores an optional array of per-argument templates using `{path}`, `{line}`, and `{column}` placeholders expanded directly into separate process arguments (never shell-joined). Absent the setting, `file.edit` launches the editor with the file path alone.

## Alternatives considered

- **In-process `.gitignore` parser (e.g. `ignore` crate)** — rejected because subtle differences on tracked-but-matching files, repo/global excludes, and worktree boundaries break trust and contradict ADR-0162's installed-Git commitment.
- **Per-batch wall-clock deadline on `git check-ignore`** — rejected because large directories with steady replies could time out and drop unignored/tracked hits; an idle deadline reset on each validated reply distinguishes large directories from stalled Git processes.
- **Sending `hit.path` from frontends or a single shell command string for editor line jumps** — rejected because `hit.path` is lossy UTF-8 on Unix and shell strings break on paths with spaces or metacharacters.

## Consequences

### Positive

- Ignore decisions match `git status` and `git check-ignore` exactly, including negation and tracked files.
- Ignored subtrees such as `target/` are pruned before listing rather than filtered after traversal.
- Hit View/Edit actions preserve exact native filenames, handle unmounted archive hits consistently, and pass paths with spaces safely to external editors.

### Negative

- Requires `[vcs] git = true` and installed `git` for `skip_git_ignored` (fails closed with typed `GitDisabled`/`GitNotInstalled` otherwise) and falls back from OS name indexes to filesystem walking when enabled.
- Users must configure `tools.editor_line_args` once for their editor to jump to lines on F4 (documented with VS Code, Notepad++, and Vim/Neovim examples).

### Neutral

- All `helm-api` and command-argument additions are backward-compatible and opt-in; existing Find searches, viewer defaults, and editor launches behave identically when unused.

## References

- Archive: `openspec/changes/archive/2026-12-05-find-ignore-rules-and-line-jump/`
- Specs: `openspec/specs/find-files/spec.md`, `openspec/specs/external-editor/spec.md`
