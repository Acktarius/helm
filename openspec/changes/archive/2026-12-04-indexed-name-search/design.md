## Context

See `proposal.md` (Why). Find today is a walk only: `FindEngine` lists each directory below up to 16 provider-qualified roots, applies the typed criteria and appends hits to a session table. Frontends read that table through bounded windows, and stop, cancel, refinement, jump and feed-to-pane all run on it (`find-files`, ADR-0073/0074/0117). That walk is correct for every VFS provider, but on a local drive with millions of entries it is I/O-bound for minutes.

The three mainstream desktop OSes each have an indexer that many users already run:

| OS | Indexer | Access | Freshness | Known omissions |
|----|---------|--------|-----------|-----------------|
| Windows | voidtools Everything 1.4 | Window-message IPC (`WM_COPYDATA` query/reply, as published in the Everything SDK IPC header) to the running Everything client | Live: NTFS USN journal | Volumes and folders the user did not add; the user's exclude list; non-NTFS volumes unless configured as folder indexes |
| macOS | Spotlight | `/usr/bin/mdfind -0 -onlyin <root> <query>`; `mdutil -s <volume>` for indexing state | Live, best effort | Hidden files and some system locations; Privacy-excluded folders; volumes with indexing disabled |
| Linux | `plocate` (preferred) or `mlocate` | `plocate -0 -i -b <pattern>`; database at `/var/lib/plocate/plocate.db` or `/var/lib/mlocate/mlocate.db` | As of the last `updatedb` run (usually daily); database mtime | `PRUNEPATHS`, `PRUNEFS` (often network and temporary filesystems), `PRUNENAMES` (often `.git`, `.hg`, `.svn`, `.bzr`) from `/etc/updatedb.conf` |

Helm's founding rules constrain the design. P1: no extra I/O on the listing path, and frontends receive only bounded windows. P2: everything must be drivable from `helm-cli`. P4: no panics in core, and tests use fakes rather than real indexers. `#[cfg(target_os)]` may appear only in `helm-platform`.

## Goals / Non-Goals

**Goals:**

- Name searches over a local drive covered by an available OS index return in about the index's own latency.
- Index answers are never wrong about what exists: every hit has been checked against the live filesystem and the full Find criteria.
- Users can always tell whether results came from an index or a folder search, and how stale the index may be. One action runs the search again through folders.
- When no index is available, `auto` is indistinguishable from today's Find apart from the source label. `off` (the default) is exactly today's Find.
- The whole capability can be exercised headless with a fake index, including faults.

**Non-Goals:**

- **No Helm-owned index, daemon, database, file watcher or background crawl.** The roadmap's "Helm Index" remains a separate future candidate. This change only queries indexers the user already runs.
- No installation, configuration, starting or elevation of Everything, Spotlight or `updatedb`. Helm never asks an indexer to re-index.
- No index use for content search, regex names, relative-path name targets or archive member search in this change (D4). These always walk.
- No index use for remote, archive or other non-Local providers. That includes SMB shares mounted as local paths unless the backend itself reports the root as covered.
- No index use in Go to (R2) folder search or filename quick search (D8).
- No Windows Search (`SystemIndex` over OLE DB), GNOME LocalSearch/Tracker or KDE Baloo backends. These are deferred, and the port allows adding them later.
- No support for the Everything 1.5 alpha instance or named-pipe IPC in this change. A 1.5-only install reports Unavailable with a reason (open question).

## Decisions

### D1. A `NameIndex` port in `helm-platform`, selected once per workspace

`helm-platform::name_index` defines:

- `NameIndex::probe(deadline) -> IndexProbe`: backend id and version text, `Available { freshness, omissions }` or `Unavailable { reason }`.
- `NameIndex::coverage(root, deadline) -> RootCoverage`: `Covered`, `NotCovered { reason }` or `Unknown`.
- `NameIndex::query(request, sink, cancel) -> Result<QueryEnd, IndexError>`: candidate absolute paths go to the sink in batches of at most 1,024. `QueryEnd` reports `Exhausted` or `LimitReached`.

`NativeNameIndex` picks the backend for the compiled OS. Core receives the port through workspace construction, just as `DiscoveryProbe`, `CredentialStore` and `Trash` are injected.

- *Rationale:* This is the established Helm port pattern. It keeps `#[cfg(target_os)]` inside `helm-platform` and lets core and the CLI run against `FakeNameIndex`.
- *Alternative rejected:* A `VfsProvider` "search" capability. Indexers are per machine, not per provider. Putting them on the VFS trait would make every provider implement a no-op, and would blur the rule that Find's correctness comes from listing.

### D2. Native backends use OS tools or published IPC, with no new crate

- **Everything:** Helm implements the 1.4 query protocol (`EVERYTHING_IPC_QUERY2`: search string, match flags, `max_results`, request flags for full path) directly over `WM_COPYDATA`. The request goes to the window of class `EVERYTHING_TASKBAR_NOTIFICATION`, and the reply comes back to a message-only window owned by the query thread. The query uses the existing `windows` 0.61 crate. The only addition is the `Win32_System_DataExchange` feature for `COPYDATASTRUCT`. Availability comes from the IPC "is database loaded" request. Coverage comes from the "is NTFS drive indexed" request for the root's drive. Folder-index coverage that the IPC cannot report is treated as `Unknown`.
- **Spotlight:** Helm calls `/usr/bin/mdfind` and `/usr/bin/mdutil` by absolute path. It never runs them through a shell, and never looks them up on `PATH`. Each pattern is passed as one argument.
- **locate:** Helm takes the first of `plocate`, then `locate` reporting itself as mlocate, found in `/usr/bin`, `/usr/local/bin` or `/bin` (never `PATH`). Other `locate` builds (busybox, slocate) report Unavailable. The age of the database file provides freshness. `/etc/updatedb.conf` is parsed only to report `PRUNE*` values as omissions and as `NotCovered` for roots under `PRUNEPATHS`.
- *Rationale:* `docs/tech-stack.md` requires a decision record for new layers and prefers existing crates. Shipping the Everything SDK DLL or `es.exe` would add a binary with its own licence and update path. The protocol is small and stable, and Helm already does Win32 messaging for drag and drop. The ADR records this, including a review of the SDK header's licence terms for re-implementing the protocol.
- *Alternative rejected:* Bundling `es.exe` or `Everything64.dll`. That adds a redistributed binary and a second process boundary, and it still needs the Everything client running.

### D3. Index candidates pass the Find matcher and fresh metadata before they become hits

For each candidate, core:

1. maps the native path to a Local-provider `VPath` and drops it unless it is under the root;
2. re-applies the unchanged Find name matcher to the basename (case, wildcard, exact, `;` alternatives);
3. checks depth from the relative path, and folder exclusions against each relative ancestor segment;
4. reads `metadata_no_follow` for the candidate, and for each ancestor directory between root and candidate. Ancestor results go into a bounded per-search cache of at most 4,096 directories. A missing entry counts as a stale index entry. An ancestor that is a directory link or junction drops the candidate, matching the walk's rule against descending directory links. A hidden ancestor drops the candidate when hidden handling is `exclude`;
5. applies kind, size, date and hidden criteria to that fresh metadata, and builds the hit row from it.

- *Rationale:* This makes index answers a checked subset of what the walk would return on the current tree. Index staleness can only hide files; it can never invent one. Hits are ordinary rows, so jump, feed, multi-rename and refinement need no index awareness. The cost is proportional to the number of candidates and their distinct ancestors, not to the size of the tree. It happens in the find worker and never on the listing path.
- *Alternative rejected:* Trusting index metadata (Everything can return size and date). It is cheaper, but it would surface deleted files and stale sizes in a file manager whose next action may be Delete or Move.

### D4. The backend query matches the same or more; untranslatable criteria walk

Each `;` alternative becomes its own backend query, and results are merged and de-duplicated by path. Queries are always case-insensitive, and diacritic-insensitive where the backend allows. Text maps to a basename substring, wildcard to the backend's basename glob, and exact to the basename glob without wildcards. Characters with special meaning in a backend's syntax are quoted or escaped. If they cannot be represented exactly, the criterion is *ineligible*; it is never approximated by a narrower query. Regex names, the relative-path target, content criteria, archive search and an empty name are ineligible in this change.

- *Rationale:* D3 removes false positives, so the only correctness risk is a backend query narrower than Helm's matcher. Requiring a translation that returns the same paths or more, and treating any doubt as ineligible, makes that risk a property-testable rule. Backend regex dialects (POSIX ERE in plocate, Everything's own regex, none in mdfind) differ from the `regex` crate. Deferring regex avoids silent mismatches.

### D5. Index or walk is chosen per root; `auto` falls back before the first hit only

`find.start` resolves `index` as the explicit argument if given, otherwise the setting. With `auto`, each root that is Local, eligible and `Covered` by an `Available` backend is answered from the index; every other root walks. Overlapping roots keep today's rule that each entry is visited once, across both sources. The reasons are typed: `setting_off`, `no_backend`, `backend_unavailable`, `root_not_local`, `root_not_covered`, `coverage_unknown`, `criteria_not_supported`, `probe_timeout`.

If an index query fails before it produces a candidate, that root falls back to the walk and records the reason. If it fails after producing candidates, it does not restart, because restarting could duplicate or reorder hits. The root is reported as partial coverage with the error. `require` turns any root that would not use the index into a typed `IndexUnavailable { root, reason }` error. This is checked at start, before the previous session is replaced or history is recorded.

- *Rationale:* Searching both panes or a selection often mixes a local drive with a remote one. Choosing per root keeps the fast path where it applies and keeps the remote side correct.

### D6. Bounded, cancellable, and kept off every other path

- Each root has a candidate limit of 100,000. Everything gets `max_results = limit + 1`. Process backends read at most `limit + 1` records and then kill the child. Overflow is reported as `index_limit_reached` partial coverage.
- Deadlines: probe and coverage take at most 2 s each. A query must produce its first batch within 10 s, or the root counts as `probe_timeout` (fallback in `auto`).
- Cancel and Stop are observed between batches. Process backends kill and reap their child, and the Everything query thread drops the reply.
- The port is called only by `find.start` and `Query::FindIndexStatus`. Listing, navigation, quick filter, quick search, Go to, folder suggestions and Settings rendering never call it. The tests prove this with a call-counting fake (P1).
- `Query::FindIndexStatus` caches its probe for 30 s per workspace, so repeatedly opening the dialog does not call the indexer each time. `refresh: true` bypasses the cache.

### D7. Results never claim more than they know

The session records a `FindSource` for each root: `Walk`, or `Index { backend, freshness, omissions, stale_entries, limited }`. `FindStatus` and `FindQueryInfo` carry these sources and the fallback reasons. An index-answered root never contributes "exhaustive" coverage. When any root was index-answered, the overall outcome is reported as complete-from-index, which is distinct from a complete folder search. The `scanned` count includes checked index candidates, so progress stays honest.

### D8. Go to (R2) and filename quick search do not use the index

`quick-search` moves the cursor within the visible, already-loaded view, so an index has nothing to add. `folder-navigation` requires queries to return "without listing directories, probing metadata or starting network requests". The query is cache-only, bounded and generation-stamped while the user types. Calling an indexer on each keystroke would break that contract and its latency. It would also mix volume-wide, possibly stale and unranked folder names into a list whose ranking rules are built on favorites, suggestions and recents. A later change could add an explicit "Search folders on this computer" hand-off from Go to into Find with `target: dirs, index: require`. That keeps the two sources separate (deferred).

### D9. Off by default, per search when wanted

`find.use_system_index` defaults to `off`. Index answers can be incomplete, and turning them on silently would change the meaning of an existing command for current users. `auto` is the only persisted on-value. `require` is a per-search choice for scripts and agents that want "fast or fail", and it is never stored as a default. The desktop Search page shows the method and its availability, so users discover the option without visiting Settings.

### D10. Settings rule 12 needs `helm-cli settings --json` and `--dry-run`

`docs/settings-ux.md` rule 12 is not yet met by `helm-cli settings` (known gap in `docs/agent-settings-guide.md`). If no other change has closed that gap when this one is implemented, this change adds `--json` output and `--dry-run` to `helm-cli settings show/set`. These flags work for any key, so the implementation is not special-cased for this one. If another change closes it first, this change only verifies that `find.use_system_index` works through it.

## Risks / Trade-offs

- **[Stale or incomplete index misleads users]** → Results are labelled per root with freshness and known omissions. Desktop and TUI keep **Search folders instead** one action away. The default is `off`. D3 guarantees no phantom hits.
- **[Backend output or protocol changes]** → Parsers are pure functions tested against recorded fixtures (NUL-separated output, `mdutil` text, `updatedb.conf`, IPC reply bytes). An unparseable reply is an `IndexError`, which falls back in `auto`, and never panics.
- **[Everything IPC blocked by integrity levels]** (Everything running elevated, Helm not) → The probe reports `Unavailable { reason: ipc_refused }` with a fix sentence.
- **[Candidate checks on a huge match set]** → The 100,000 limit per root, the bounded ancestor cache and batch streaming bound the work. Hits stream into the bounded window as they are checked.
- **[Spotlight omits hidden files by default, and Find includes hidden entries by default]** → The omission is reported on every Spotlight-answered root. Whether `auto` should walk instead when hidden entries are included is an open question.
- **[Unicode normalization]** (macOS NFD) and Windows case rules → Path mapping goes through the Local provider's own name handling, and the name match is re-applied by Helm. A mismatch can only drop a candidate, never add one. Fixtures cover both.
- **[Runtime coverage]** → Only the implementer's platform can be smoke-tested against a real indexer. The other backends are compile- and unit-tested only, and `verify-evidence` says so explicitly.

## Open Questions

1. Should the Spotlight backend count as eligible under `auto` when hidden entries are included (today's Find default), or walk instead? The proposal uses it and labels the omission.
2. Should `auto` refuse a locate database older than a threshold (for example 48 h), or only label its age? The proposal only labels it, with no extra setting.
3. Should Everything 1.5 (named-pipe IPC, separate instance name) be supported in this change or a follow-up?
4. Should Windows Search (`SystemIndex`) be a second Windows backend for users without Everything? It is deferred here because of the OLE DB/COM surface and freshness semantics.
5. Licence review of re-implementing the Everything IPC protocol from the SDK header, to be recorded in the ADR before the Windows backend merges.
