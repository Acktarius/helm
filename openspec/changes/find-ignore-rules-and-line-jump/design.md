## Decisions

Use Git itself for ignore semantics so results agree with the user's repository, including nested `.gitignore`, negation, `.git/info/exclude` and `core.excludesFile`. For each worktree touched by a search, keep one `git check-ignore --stdin -z` process (via `helm-vcs`) and send each directory's children as a batch before descending. `check-ignore` does not report tracked paths, so tracked files survive even when a pattern matches them.

The criterion requires Git integration to be enabled and installed. Otherwise it is unavailable with a reason; Find never silently falls back to its own pattern parser. Roots outside any worktree, and non-local providers, ignore the criterion and report that in coverage.

The criterion is explicit, matching the find-files rule against silent default exclusions. Saved searches and last-used criteria remember it.

Content matching already streams; record the 1-based line and column of the first match by counting newlines in scanned chunks. The viewer's goto-line opens at that line.

The editor line form is a setting holding argument templates with `{path}`, `{line}` and `{column}` placeholders, for example `["--goto", "{path}:{line}:{column}"]`. Without it, `F4` opens the file normally. Arguments stay an argv vector.

Do not add the `ignore` or `grep-searcher` crates in this change.
