# 0203. Read Git revisions via `git ls-tree` and a long-lived `git cat-file --batch`

- **Status**: Accepted
- **Date**: 2026-12-15
- **Area**: `helm-vcs`, `helm-vfs`, `helm-core`, `helm-api`, frontends
- **Related**: `openspec/changes/archive/2026-12-15-git-revision-browse/`, [ADR-0162](0162-run-optional-git-scans-in-the-workspace.md), [ADR-0201](0201-read-git-file-versions-into-capped-temp-files-for-the-diff-session.md)

## Context

`git-revision-browse` exposes any commit, branch, or tag of a local Git worktree as a read-only VFS folder in a Helm pane so ordinary file tools (View, Quick View, Find, File Diff, Copy out, Directory Compare, and Directory Sync) work directly on historical trees without altering the checkout. We needed to decide whether to back this `VfsProvider` with the installed `git` executable (`git ls-tree -z --long` plus a long-lived `git cat-file --batch` process) or embed the Rust `gix` library (`gitoxide`).

Per `design.md`, we measured the `git` CLI approach on Windows (`git version 2.55.0.windows.5`, `S:\Projects\helm`: 14,303 tracked files, 1,845 commits, packed object store) before choosing:

| Operation (Windows, direct process launch, no shell) | Measured latency |
| --- | --- |
| `git ls-tree -z --long HEAD` (root tree) | 94.6–108.7 ms (median 96.5 ms) |
| `git ls-tree -z --long HEAD:crates/helm-core/src/workspace` (~100 entries) | 97.7–109.0 ms (median 100.0 ms) |
| `git ls-tree -r -z --long HEAD` (14,303 files, packed) | 259.8–293.6 ms (~12 µs/entry after ~95 ms process startup) |
| Long-lived `git cat-file --batch`: spawn | 10.8 ms |
| Long-lived `git cat-file --batch`: first blob (init + pack index) | 135.2 ms |
| Long-lived `git cat-file --batch`: next 99 blobs (3.6 MB total) | 158.1 ms (**1.60 ms/blob**) |
| Long-lived `git cat-file --batch`: 10 tree lookups (warm) | 26.7 ms (**2.67 ms/tree**) |
| Partial clone (`--filter=blob:none`) with `GIT_NO_LAZY_FETCH=1` | `ls-tree -z --long` exits 0 with size `BAD`; `cat-file --batch` returns `<oid> missing` — zero network fetches |

We also tested a synthetic 1,000-entry directory with loose (unpacked) objects, where `ls-tree -z --long` took 2.45–3.25 s because `--long` opens each loose object header on NTFS; packed repositories (normal clones and post-gc repos) read sizes from packfile indexes in ~12 µs/entry.

## Decision

1. **Use the installed `git` executable — no `gix` dependency.** `GitRevisionProvider` in `helm-vcs` implements `helm_vfs::VfsProvider` by listing directories with `git --no-optional-locks -c core.fsmonitor=false ls-tree -z --long` and streaming blobs through one long-lived `git --no-optional-locks -c core.fsmonitor=false cat-file --batch` process per open revision. Both launch directly without a shell and strip ambient `GIT_*` override variables (matching existing `helm-vcs` hygiene).
2. **Hard-disable lazy fetching on partial clones.** Every revision-provider Git process sets `GIT_NO_LAZY_FETCH=1` and `GIT_TERMINAL_PROMPT=0`. Missing blobs appear with size `BAD` in `ls-tree --long` (treated as unavailable on read) and `<oid> missing` in `cat-file --batch` (mapped to a typed unavailable `VfsError`), never triggering a network fetch.
3. **Cache immutable directory listings per provider instance.** Because a revision route resolves its ref to a fixed commit OID at open time (`git rev-parse --verify <ref>^{commit}`), every tree in the provider is immutable. Caching parsed directory listings in memory makes repeated `list`, `metadata`, and `read` path-to-OID lookups sub-millisecond with zero extra `ls-tree` spawns, keeping repeated folder navigation well inside the 50 ms budget while first-visit listing runs asynchronously on `ListingSession`'s worker thread (~100 ms on Windows, inside the 150 ms directory-enumeration budget).
4. **Cap and reap long-lived `cat-file --batch` processes.** Each `GitRevisionProvider` spawns `cat-file --batch` lazily on first read, closes stdin and terminates/reaps its child process group on `Drop` (when the revision mount unmounts), and `Workspace` caps open revision mounts per workspace (evicting unreferenced mounts first, refusing new mounts if all slots are held by open tabs).

## Alternatives considered

- **Embed `gix` (`gitoxide`)** — would avoid the ~95 ms Windows process-creation overhead on first-visit `ls-tree`, but introduces a large transitive dependency graph (~50+ crates), increases compile times and binary size, and requires maintaining parity with Git's own config, extensions (`sha256`, `reftable`, `partialClone`, linked worktrees, alternates, `safe.directory`). Rejected because the CLI + long-lived `cat-file --batch` + immutable directory cache meets our listing and streaming budgets with zero new dependencies. Revisit only if cold Windows first-open latency or very large unpacked trees become a real-world bottleneck.
- **Spawn `git cat-file blob <oid>` per file read** — rejected: pays ~95–135 ms per file on Windows, making Find, Copy out, and Directory Sync content comparison ~60× slower than a long-lived `cat-file --batch` worker (1.60 ms/blob).
- **Materialize a whole revision into a temp directory (`git archive`)** — rejected: violates P1 memory/disk budgets on large repos and wastes time extracting files the user never reads.

## Consequences

### Positive
- Zero new third-party crates added to the workspace.
- Full compatibility with Git features (packed repos, worktrees, SHA-256 object format, partial clones, submodules, LFS pointers) via the user's installed Git.
- Streaming blob reads at ~1.6 ms/blob without buffering whole files in memory or on disk.

### Negative
- Cold first-visit directory listing on Windows incurs ~95–100 ms Git process startup (mitigated by background listing worker and per-directory immutable caching).
- Unpacked repositories with thousands of loose blobs in one folder pay loose-object stat cost on first listing of that folder.

### Neutral
- Follows the same shell-free, `GIT_*`-scrubbed process discipline as ADR-0162 and ADR-0201.
- Keeps the `VfsProvider` boundary clean so swapping the backend to `gix` later would stay localized inside `helm-vcs`.

## References

- Archive: `openspec/changes/archive/2026-12-15-git-revision-browse/`
- Specs: `openspec/specs/vcs-git-revision-vfs/spec.md`, `openspec/specs/directory-compare/spec.md`
- Docs: `docs/running-helm.md`, `docs/user-guide.md`
