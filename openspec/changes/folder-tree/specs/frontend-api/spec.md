## ADDED Requirements

### Requirement: Folder tree windows cross the API as bounded typed data
`helm-api` SHALL expose `Query::FolderTree { view, offset, len }`, where `view` is `Shared`, `Side(left|right)` or `Tab(tab_id)`, returning a window of at most 256 visible rows. Each row SHALL carry an opaque node id, name, path, depth, kind (`folder`, `archive`, `link`), hidden flag, state (`not_loaded`, `loading` with phase, `expanded`, `collapsed`, `no_subfolders`, `truncated` with omitted count, `failed` with a typed error, `unavailable` with a typed reason), whether it is the followed folder, and whether it holds the tree cursor. The result SHALL also carry the total visible rows, generation, root label and route, followed pane or tab, cursor index, focused flag, pending load count, and a typed `no_folder_tree` state when the followed route is not a folder route. Tree commands SHALL accept a view and a node id or `path`. `Event::FolderTreeChanged { view, generation }` SHALL be invalidation-shaped. All additions SHALL be additive and guarded by the schema snapshot.

#### Scenario: Tree window respects its bound
- **WHEN** a consumer requests `FolderTree` with `len = 1000`
- **THEN** the result holds at most 256 rows and reports the full visible total

#### Scenario: Tree event carries no rows
- **WHEN** a node finishes loading
- **THEN** the bus emits `FolderTreeChanged` with the view and new generation and no row data, and the consumer re-queries its window

#### Scenario: Snapshot covers the tree contract
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the `FolderTree` query, result, row, view, node state and event shapes match the committed snapshot
