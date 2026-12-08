## RENAMED Requirements

- FROM: `### Requirement: Recent folders are separate session state`
- TO: `### Requirement: Recent folders persist across restarts`

## MODIFIED Requirements

### Requirement: Recent folders persist across restarts
Core SHALL record at most 200 unique successful folder visits, ordered by recent visit sequence. Each successful navigation generation SHALL count once, including empty folders; failure, cancellation, highlights, enumeration batches and passive tab switches SHALL NOT count. `navigation.record_recent_folders` SHALL be a typed setting defaulting true, documented in a checked example, and SHALL be the only switch for recording and keeping recents.

While the setting is on, core SHALL keep recents across restarts in a recent-folders store that is separate from the session, favorites and folder-suggestions stores and owned by core; frontends SHALL reach it only through typed commands and queries. The store SHALL hold, per record, only a local folder path in lossless form and its order; it SHALL NOT hold timestamps, visit counts, file names or remote routes, and SHALL hold at most 200 records, keeping the newest. A visit SHALL be saved only when the folder-suggestions eligibility rules admit it (a completed listing of a local folder on a cached fixed volume that is not temp, trash, Helm's data folder or an unknown volume; network and removable volumes only when their existing include settings are on; not matched by a user exclusion pattern), decided from cached data. Recents of the running session that are not eligible (including remote and archive folders) SHALL stay in memory only.

At workspace start core SHALL restore the stored recents in their saved order, newest first, before visits of the new session. Saving SHALL be debounced and SHALL NOT perform I/O on the navigation or query path. Each save SHALL run under a cross-process lock, reload the store, merge this process's unsaved visits as newer than every stored record, keep the newest 200, write atomically and refresh the in-memory list from the merged result, so that several Helm processes keep one shared list. A save SHALL re-read the setting inside the lock and write nothing when it is off.

Disabling the setting and Clear recent SHALL clear in-memory recents, discard unsaved visits, and delete the store and its temporary and recovery siblings, reporting a typed outcome that names any file that could not be deleted. A process whose last-read store was deleted or replaced SHALL discard its unsaved visits and its restored records at its next save, so that cleared folders do not return. Clear recent SHALL preserve favorite records, folder suggestions and per-tab Back/Forward history. Forgetting or never-suggesting a folder, which already removes it from in-memory recents, SHALL also remove it from the recent-folders store at the next save, and a process that later saves SHALL NOT restore it.

A store that cannot be read as a valid current-version document SHALL be moved aside and treated as empty; a store with a newer version SHALL be neither loaded nor overwritten. Both SHALL be reported once as a store diagnostic and SHALL NOT block browsing or search.

#### Scenario: Streaming navigation records one visit
- **WHEN** a successful listing arrives in many batches
- **THEN** the destination appears once in recents, and cancelled or failed navigation does not add a visit

#### Scenario: Recents survive a restart
- **WHEN** the user visits local folders `A`, `B` and `C` in that order, the process exits after the debounced save, and a new process opens the workspace
- **THEN** a Recent folder query with empty text returns `C`, `B`, `A` in that order without listing any directory

#### Scenario: Ineligible visits stay in memory
- **WHEN** the user visits a temp folder, an SFTP folder and a local project folder, and the process restarts
- **THEN** before the restart all three are recents; after it only the local project folder is restored

#### Scenario: Two processes share one list
- **WHEN** a desktop process visits `A` and a TUI process visits `B` afterwards, and both save
- **THEN** the store holds `B` then `A`, and each process lists both after its next save

#### Scenario: Clear is not undone by another process
- **WHEN** the desktop clears recents while a TUI process still holds restored records and an unsaved visit, and the TUI later saves
- **THEN** the store contains none of the cleared folders and the TUI no longer lists them

#### Scenario: Disable and restart do not retain activity
- **WHEN** `navigation.record_recent_folders` is set false while recents are stored, and the workspace later restarts
- **THEN** recents are empty, the store file is deleted and the outcome reports it, saved favorites remain, and no recent record is restored at the next start

#### Scenario: A forgotten folder stays forgotten after restart
- **WHEN** the user forgets a suggested folder that is also a stored recent, and the process restarts after the next save
- **THEN** the folder is in neither the recents nor the suggestions

#### Scenario: Damaged store does not block browsing
- **WHEN** the recent-folders file is not valid TOML at workspace start
- **THEN** it is moved aside, recents start empty, one store diagnostic is reported, and navigation and folder search work

### Requirement: Ranking and source identity are predictable
Search SHALL match every query word against label, alias, group or path text without changing the underlying path. Match classes SHALL order results as: exact alias/name; prefix or segment start; substring; subsequence where each word's first matched character starts a field or follows `/`, `\`, space, `-` or `_`; any other subsequence. A query word matches by subsequence when its characters appear in order, with gaps, within one field. Subsequence matches SHALL be included even when direct matches exist and SHALL always rank after every direct match. Destination-mode search SHALL keep direct matching only. Ties SHALL use favorite status, saved order or recent visit sequence, then stable ID. Combined folder results SHALL deduplicate by typed logical target and expose source/existing-tab information. Open tabs results SHALL retain distinct tab IDs and explicit switch-tab semantics. Filesystem canonicalization and globally lowercasing target identities SHALL NOT be used for deduplication.

#### Scenario: Duplicate labels show their distinct parents
- **WHEN** favorites share label `src` with parents `client-a` and `client-b` and the query is `client-b src`
- **THEN** the matching destination retains the `client-b` target and stable ID without changing either favorite

#### Scenario: Existing tab is an explicit action
- **WHEN** a favorite's target already appears in another tab
- **THEN** its ordinary action still opens in the requested target, while an Open tabs result switches to its named existing tab

#### Scenario: Case-sensitive targets remain distinct
- **WHEN** two logical paths differ only by case on a case-sensitive provider
- **THEN** display-text matching can find both but deduplication does not merge their identities

#### Scenario: Loose matches appear below direct matches
- **WHEN** a favorite is named `hlm-reports`, a recent folder is `Projects/helm`, and the query is `hlm`
- **THEN** `hlm-reports` is returned first as a prefix match and `Projects/helm` is also returned, after it, as a subsequence match

#### Scenario: Word-start loose matches rank first among loose matches
- **WHEN** recents `Projects/helm` and `docs/schelm` exist, `docs/schelm` was visited more recently, and the query is `hlm`
- **THEN** both are subsequence matches and `Projects/helm` ranks first because its match starts at a word start

#### Scenario: Destination mode stays direct
- **WHEN** a destination-mode query `prjhlm` matches `Projects/helm` only by subsequence
- **THEN** that folder is not returned as a destination

## ADDED Requirements

### Requirement: Saved connections are a folder-query source
Folder search with non-empty text in the All source SHALL also match saved SFTP and SMB connections by nickname, host and share, using the cached saved-connection list only. Matching SHALL NOT start connection attempts, list directories or probe metadata. Each matching connection SHALL appear once as a row whose typed target is the connection's saved root, whose name is the connection's nickname, and which carries an additive connection observation with its kind and cached connected state. A connection row SHALL rank by the shared match classes and, within a class, after favorite, project, recent and open-tab rows, and SHALL deduplicate with any favorite or recent row that has the same typed target. Connection rows SHALL NOT appear for empty text, in the Favorites, Recent, Open tabs, Suggested or Project filters, in destination mode, or in the quick menu. Activating a connection row SHALL use the shared folder activation for that target, which may connect. Desktop and TUI pickers SHALL label connection rows as connections; helm-cli SHALL include the observation in its JSON output.

#### Scenario: Find a server by nickname without connecting
- **WHEN** a saved SFTP connection is nicknamed `nas-backup`, it is not connected, and the query is `nas`
- **THEN** the results include one connection row for `nas-backup` with its kind and connected state, and no connection attempt or provider call occurs

#### Scenario: Activation connects only on open
- **WHEN** the user activates the `nas-backup` connection row
- **THEN** the shared folder activation opens the connection's root in the requested pane, connecting at that moment

#### Scenario: Favorite and connection with the same target show once
- **WHEN** a favorite targets the root of saved connection `nas-backup` and the query is `nas`
- **THEN** one row is returned with the favorite's identity and the connection observation

#### Scenario: Empty and filtered queries omit connections
- **WHEN** All is queried with empty text, or the Recent filter is queried with `nas`
- **THEN** no connection rows are returned
