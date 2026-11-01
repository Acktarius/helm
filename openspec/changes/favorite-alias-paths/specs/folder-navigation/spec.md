## ADDED Requirements

### Requirement: Alias paths are an explicit path form
The shared explicit-path parser SHALL classify entry text whose first character is `@` as an alias path of the form `@<alias>` or `@<alias><separator><rest>`. The alias SHALL end at the first separator or at the end of the text. `/` SHALL be a separator on every platform, and `\` SHALL also be one on Windows. The alias SHALL be compared using the favorites store's Unicode lowercase comparison key. It SHALL match only a favorite's alias, never a label, group name, path segment, recent folder or open tab. The rest SHALL be joined below the favorite's folder as literal segments, with no case change and no glob, environment-variable, template or `~` expansion. Empty and `.` segments SHALL be dropped. A `..` segment SHALL be accepted only while the joined path stays at or below the favorite's folder. A trailing separator SHALL be kept as explicit directory intent. Alias paths SHALL NOT depend on the captured invoking folder. Text whose first character is not `@` SHALL be classified and resolved exactly as it was before this change.

#### Scenario: Alias with a sub-path resolves below the favorite
- **WHEN** a favorite with alias `logs` targets the local folder `/var/log/app` and `@Logs/2026/` is entered
- **THEN** the classification is an alias path for that favorite ID, with stored alias `logs`, destination `/var/log/app/2026` and explicit directory intent

#### Scenario: Parent traversal cannot leave the favorite
- **WHEN** `@logs/../../etc` is entered
- **THEN** resolution returns a typed invalid-alias-path error whose reason says the path escapes the target, and no destination is produced

#### Scenario: Ordinary text is never reinterpreted
- **WHEN** the recorded corpus of ordinary search text and explicit paths is classified, including `logs`, `work @logs`, `./@eaDir`, `/data/@eaDir`, `~/x` and a Windows drive path
- **THEN** every classification and resolution is identical to the golden results recorded before this change

#### Scenario: Alias path needs no filesystem base
- **WHEN** the picker was opened on a route without a filesystem base and `@logs/x` is entered
- **THEN** the alias path resolves, while `./x` is still rejected with 8b's missing-folder-context error

### Requirement: Alias resolution is pick-only and never connects or executes
Resolving an alias path SHALL use pick-only resolution. It SHALL return the same typed destination that activation would use, together with its display form, favorite ID, stored alias spelling, directory intent and the store revision it was resolved at. It SHALL NOT change any pane, tab, cursor, selection, history, recent-folder record or connection. It SHALL NOT list directories, probe metadata, read the store file or start network requests. A remote favorite SHALL resolve to its saved-connection reference with the rest appended to its provider-relative path, and SHALL NOT start a connection attempt or a sign-in prompt. A favorite whose target needs repair SHALL produce a typed needs-repair error naming its ID and cause. A favorite that does not denote exactly one folder SHALL produce a typed not-a-folder-destination error. A favorite whose target is resolved at open by another change SHALL be resolved by that target kind's own pick-only rules before the rest is appended. Navigating to an alias path SHALL be explicit-path navigation, not an activation of the favorite. An alias path SHALL never run a command, a shell or a program.

#### Scenario: Remote alias does not connect
- **WHEN** `@server/logs` is resolved while the favorite's saved connection is disconnected
- **THEN** the result is the durable saved-connection reference with `logs` appended, and no connection attempt, listing or sign-in prompt starts

#### Scenario: Resolution and completion do no I/O
- **WHEN** 1,000 aliased favorites are cached and alias paths are repeatedly resolved and completed
- **THEN** the counters record zero provider calls, zero store-file reads and zero network requests, and no pane state changes

#### Scenario: Repair-needed favorite is not guessed
- **WHEN** the alias belongs to a favorite whose saved connection was forgotten
- **THEN** resolution returns a typed needs-repair error with that favorite's ID, and no substitute connection or path is chosen

### Requirement: Unknown and unavailable aliases fail with typed errors
An alias that matches no favorite SHALL produce a typed unknown-alias error. The error SHALL carry the entered name, at most 5 suggestions and a hint to enter `./@<name>` for a literal relative name. Suggestions SHALL list aliases that share the normalized prefix, in saved order, then favorites whose label equals the name, each with its ID. Resolution SHALL NOT fall back to a relative path, a label match, a unique prefix or a folder search. When favorites are unavailable (no store attached, a store load failure, or no valid revision yet), resolution SHALL return a typed alias-unavailable error that carries the cause and is distinct from unknown-alias. An empty alias, an alias longer than 64 UTF-8 bytes, a character the alias token rule forbids, or a `\` on a platform where it is not a separator SHALL produce a typed invalid-alias-path error that names the reason. Every failure SHALL leave the entered text unchanged and SHALL NOT navigate.

#### Scenario: Prefix is not a match
- **WHEN** aliases `logs` and `local` exist and `@lo` is submitted
- **THEN** a typed unknown-alias error lists `logs` and `local` as suggestions, and no navigation occurs

#### Scenario: Labels are not aliases
- **WHEN** two favorites are labelled `src`, neither has alias `src`, and `@src` is submitted
- **THEN** a typed unknown-alias error lists both favorites with their IDs as suggestions, and neither is chosen

#### Scenario: Store failure is not an unknown alias
- **WHEN** the favorites store failed to load and `@logs` is submitted
- **THEN** a typed alias-unavailable error carries the load diagnostic instead of reporting that `logs` does not exist

#### Scenario: Literal folder name hint
- **WHEN** `@eaDir` is submitted and no alias `eaDir` exists
- **THEN** the unknown-alias error includes the `./@eaDir` hint, and no directory is listed to check whether that folder exists

### Requirement: Alias completion is bounded and cache-only
While the entry text is `@` followed by a partial alias with no separator, core SHALL offer alias completions from the in-memory favorites cache. The exact normalized match SHALL come first, followed by prefix matches in saved favorite order. Each completion SHALL carry the stored alias spelling, the favorite label and ID, and the display destination. Windows SHALL default to 20 completions and hold at most 50, and SHALL report whether more exist. A request for more than 50 SHALL return a typed invalid-limit error. Completion SHALL NOT read the store file, list directories, probe metadata or use the network. After a separator, a surface that offers 8b's local folder completion SHALL complete the resolved local parent through that bounded asynchronous completion, and the offered text SHALL keep the `@alias/` prefix. A remote alias target SHALL receive no live child completion. Superseded completion replies SHALL be ignored through 8b's query generations.

#### Scenario: Completion window is bounded and deterministic
- **WHEN** 300 aliases share the prefix `p` and `@p` is completed with the default window
- **THEN** 20 suggestions arrive in exact-then-saved order, more is reported, and zero I/O occurs

#### Scenario: Child completion keeps the alias form
- **WHEN** `@proj/sr` is typed in the picker for a local favorite whose folder contains `src`
- **THEN** the offered completion text is `@proj/src/`, and its resolved destination is that child folder

### Requirement: The resolved destination is shown before commit and rechecked at commit
Every surface that accepts alias paths SHALL display the resolved destination before the user commits. The display SHALL include the display path, the favorite label and, for a remote target, the saved connection's name. A commit SHALL use the displayed resolution. If the store revision changed and the alias now resolves to a different destination, or no longer resolves, the commit SHALL be refused with a typed stale-resolution result. The new resolution or error SHALL then be displayed, and nothing SHALL be navigated, submitted or started until the user commits again. A revision change that leaves the resolution identical SHALL NOT block the commit.

#### Scenario: Alias re-pointed before Enter
- **WHEN** `@logs` is displayed as `/var/log/app`, another process changes that favorite's target to `/srv/log`, and the user presses Enter
- **THEN** no navigation occurs, and the picker shows `/srv/log` as the new resolution, which needs a second deliberate Enter

#### Scenario: Unrelated store edit does not block
- **WHEN** another favorite is renamed between display and commit of `@logs/2026`
- **THEN** the commit proceeds to the displayed destination

#### Scenario: Native child and stale alias observations match their exact current tabs
- **WHEN** a native child completion is published and its alias parent is later repointed before commit, with display-identical native and text tabs open
- **THEN** the child's observation identifies only its exact typed child tab; the stale current outcome identifies only the repointed exact typed child tab with its live route generation, and a second deliberate SwitchTab activates that tab without touching the source listing

### Requirement: Only folder-entry surfaces treat `@` specially
Alias paths SHALL be accepted by: the Favorites & folders picker's path entry, whether opened from Ctrl+D, the toolbar, a pane's path-bar star or Go to folder; the transfer destination field; the `find.start` root text; the terminal picker; `helm-cli` file and folder path arguments; and the text-path arguments of shared workspace commands. `@` SHALL NOT be special in listing names or row activation; rename, new-folder, new-file and multi-rename names; quick filter, find name and content patterns, viewer search, or palette, help and settings search; the favorite editor's label, alias and target fields; connection, config, store and fixture path fields; environment variables; typed wire paths, routes, stored targets, session or queue data; or dropped and pasted file lists. A resolved alias path SHALL be passed on as a typed destination, and the `@alias` text SHALL NOT be persisted as a destination anywhere.

#### Scenario: A folder named @types opens from the listing
- **WHEN** a listing row named `@types` is activated
- **THEN** the pane enters that folder, and no alias resolution occurs

#### Scenario: Names keep a leading @
- **WHEN** a file is renamed to `@draft.txt`, or a folder is created as `@eaDir`
- **THEN** the name is exactly the typed text, with no alias lookup

#### Scenario: Favorite targets do not chain aliases
- **WHEN** a favorite's target field is set to `@logs/x` in the manager or through the edit command
- **THEN** the edit is refused with a typed error explaining that aliases are not stored as targets, and the favorite is unchanged
