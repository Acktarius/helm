# 0166. Use OS name indexers as an optional Find source; Helm keeps no index of its own

- **Status**: Accepted. [ADR-0209](0209-default-find-to-auto.md) supersedes the default setting only.
- **Date**: 2026-12-03
- **Area**: Find, workspace and OS integration
- **Related**: [Indexed name search design](../../openspec/changes/archive/2026-12-04-indexed-name-search/design.md)

## Context

Find walks the VFS tree under each search root. A name search over a whole drive can take minutes even when an installed indexer already has candidate paths. An index can be stale or omit parts of the tree, and Helm needs to check what it shows before users act on the results.

## Decision

Use an installed name index as an optional, read-only source for Find. Helm keeps no index of its own. Inject `NameIndex` at workspace construction, with separate calls for availability, root coverage and batched candidate paths. `NativeNameIndex` selects the backend for the OS, and platform-specific code stays in `helm-platform`. A workspace can omit the port or supply a fake for tests.

- **Windows** uses Everything 1.4's Unicode `QUERY2` request (`EVERYTHING_IPC_COPYDATA_QUERY2W`) over `WM_COPYDATA`, with replies sent to a message-only window. It probes database readiness and NTFS drive coverage through IPC. Folder-index coverage that IPC cannot establish is `Unknown`. Use `Win32_System_DataExchange` on the existing `windows` 0.61 crate. Helm ships neither the Everything SDK DLL nor `es.exe`.
- **macOS** uses Spotlight through `/usr/bin/mdfind` for queries and `/usr/bin/mdutil` for indexing status.
- **Linux** looks for `plocate` first, then a `locate` executable that identifies itself as mlocate, in `/usr/bin`, `/usr/local/bin` and `/bin`. The database timestamp gives its age. `PRUNE*` settings in `/etc/updatedb.conf` describe omissions, and roots under `PRUNEPATHS` are reported as uncovered.

Run the macOS and Linux tools by absolute path, without a shell or a `PATH` lookup. Pass each pattern as one argument. The backends use existing dependencies and the standard library.

Use the index only when the query can match at least as many paths as Find's name matcher within the indexed data. Query each semicolon-separated alternative separately and deduplicate by path. Criteria that cannot be translated safely, including regex, relative-path matching, content, archive search and an empty name, use the walk in `auto` mode.

Treat every returned path as a candidate. Core checks that it is under the local root, reruns the Find name matcher, and applies depth and folder exclusions. It reads fresh metadata without following links for the candidate and its ancestors. This enforces kind, size, date and hidden criteria and rejects paths reached through directory links or junctions. Core builds the hit from the fresh metadata.

Keep `find.use_system_index` off by default. Users can save `auto` to use the index for eligible local roots with confirmed coverage, or choose `require` for one search to fail if the index cannot be used. Only `find.start` and `FindIndexStatus` call the port. The desktop Search page shows the chosen method and index availability. Go to stays cache-only while the user types, and filename quick search moves within the loaded listing.

## Alternatives considered

- **Maintain a Helm index.** Helm would own scanning, storage and freshness alongside the indexers already on the machine.
- **Add search to `VfsProvider`.** A system index belongs to the machine. Putting it on the VFS trait would make unrelated providers expose a search capability.
- **Bundle the Everything DLL or `es.exe`.** Either binary adds a redistribution and update obligation while still requiring the Everything client to be running. `es.exe` also adds a helper process to each invocation.
- **Trust index metadata.** Deleted paths and stale sizes could appear in results used for file operations.

## Consequences

Eligible name searches can avoid walking the tree. An index can miss files, so Find reports each root's source, freshness and known omissions and offers a folder walk. Fresh metadata checks add work for each candidate and its ancestors. Helm owns the platform adapters and must handle unavailable tools and unparseable replies.

### Everything IPC licence review

In the official SDK archive, `include/Everything.h` and `src/Everything.c` carry MIT-form permission notices that require both the copyright and permission notices in copies or substantial portions. The archive has no standalone licence file, and `ipc/everything_ipc.h` has no explicit licence notice. voidtools publishes a separate licence text headed "Everything" and documents direct `WM_COPYDATA` access. [SDK archive](https://www.voidtools.com/Everything-SDK.zip), [Everything licence](https://www.voidtools.com/License.txt), [SDK documentation](https://www.voidtools.com/en-us/support/everything/sdk/).

**Conclusion.** Helm's Windows backend is its own Rust code. It copies no SDK source file, header or DLL. It uses only the wire facts the protocol needs to interoperate: the window class name, message and command numbers, flag values and the record layouts of `QUERY2W` and `LIST2W`. Those are functional interface facts, and voidtools documents them publicly for exactly this use. Even if they were treated as taken from the MIT-licensed SDK files, the MIT terms allow use with the notice kept. So the backend needs no licence change and no bundled notice. The source module cites the voidtools IPC documentation as the protocol reference. If a later change copies SDK code verbatim, it must carry the SDK's MIT copyright and permission notice.

## References

- [Indexed name search proposal](../../openspec/changes/archive/2026-12-04-indexed-name-search/proposal.md)
- [Indexed name search specification](../../openspec/specs/indexed-name-search/spec.md)
- [voidtools IPC documentation](https://www.voidtools.com/support/everything/sdk/ipc/)
