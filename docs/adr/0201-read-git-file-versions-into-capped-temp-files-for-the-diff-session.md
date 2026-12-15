# 0201. Read Git file versions into capped temporary files and compare them with the existing diff session

- **Status**: Accepted
- **Date**: 2026-12-15
- **Area**: `helm-vcs`, `helm-core`, `helm-api`, frontends
- **Related**: `openspec/changes/archive/2026-12-15-git-quick-view-diff/`, [ADR-0162](0162-run-optional-git-scans-in-the-workspace.md), [ADR-0199](0199-external-vcs-quick-actions-via-shared-process-runner.md)

## Context

Git Changes shows which files changed; users next need what changed: the staged diff (`HEAD` → index), the unstaged diff (index → working tree), the file's history and who last touched a line. Helm already has a `DiffSession` (text and binary windows, whitespace/case options, hex mode) and a viewer session, both of which read files through paths. Git versions live in the object store, not on disk, and history and blame can be slow on large repositories, so they must not run while the user is just moving the cursor.

## Decision

1. **Versions become capped temporary files.** `helm-vcs::file::read_blob` resolves an object ID (`git ls-files -s` / `git rev-parse HEAD:<path>`, `--literal-pathspecs`, no shell), checks `git cat-file -s` against a cap (32 MiB per side) before reading, and writes the bytes into a `TempDir` owned by the comparison or viewer session; the folder goes away with the session. Above the cap Helm reports the limit instead of diffing. Missing sides (added, deleted, untracked) are empty and labelled.
2. **One diff engine.** `DiffSession::start_prepared` runs the blob reads on the diff worker, then compares the two files like any other comparison; `DiffWindowAnswer.labels` names the sides ("HEAD: …", "Staged: …", "On disk: …", "<short oid>: …"). Changing options re-reads the same Git versions. Helm never rewrites content; working-tree differences from checkout filters show as "On disk" with the whitespace toggle.
3. **Browsing never runs Git.** Quick View offers the diff mode from the pane's existing Git status scan; Git runs only when the user picks a diff, opens history or asks for blame.
4. **Latest request wins, one process at a time.** History and blame run on a `helm-vcs::Latest` worker with one replaceable pending slot: a new request cancels the running one and replaces any queued one, so cursor movement costs at most one Git process. History pages (50 commits, `git log --follow -z`) pin the page-1 start commit and slice by offset, so later pages keep both sides of merges. Blame (`--porcelain -L`) runs only on explicit request for a bounded window (at most 500 lines) and is cancellable; opening another file's history drops it.
5. **Gated like every Git feature.** `[vcs] git` (ADR-0162) gates every command and query; turning Git off drops the shown diffs, history and blame without running Git.

## Alternatives considered

- **A revision VFS provider (`git:` paths)** — browse any commit as a folder and diff through ordinary paths. More general, but a much larger boundary (listing, metadata, watch semantics for immutable trees); deferred to revision browsing, which may replace the temporary files later.
- **Parse `git diff` output** — fast for text, but loses Helm's own alignment, windows, binary/hex mode and options, and would be a second diff engine to keep consistent.
- **In-memory blobs** — avoids temp files but bypasses the path-based diff and viewer sessions and makes the size bound a memory bound.
- **Cursor-driven history/blame** — rejected: one Git process per cursor move on large repos (P1).

## Consequences

### Positive
- Staged, unstaged, history and blame reuse the existing comparison and viewer windows in desktop, TUI and `helm-cli`.
- The cost of a Git version is bounded on disk and in time, and never paid while browsing.

### Negative
- Each compared version is written to a temporary file (up to 32 MiB per side).
- Quick View's diff reflects the last pane scan; a change made outside Helm shows after the next scan.

### Neutral
- Commands and queries are additive in `helm-api` (snapshot updated); the palette gains `git.file_history` and `git.quick_view_diff` without default chords.

## References

- Archive: `openspec/changes/archive/2026-12-15-git-quick-view-diff/`
- Specs: `openspec/specs/vcs-git-file-diff/spec.md`, `openspec/specs/quick-view/spec.md`
- Docs: `docs/user-guide.md` § Git diffs, file history and blame; `docs/running-helm.md` § Git Changes
