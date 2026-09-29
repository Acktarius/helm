## Context

See proposal.md (Why). Current code, grounded before 8b lands:

- `crates/helm-core/src/workspace/hotlist.rs` keeps a name-keyed `Hotlist` of `HotlistEntry { name, path: VPath }`. `hotlist_go(name)` calls `navigate_tab` on the active tab. `crates/helm-core/src/hotlist_store.rs` reads and writes v1 TOML (`SCHEMA_VERSION = 1`) with reload, temporary sibling and rename. 8b (`workspace-favorites-navigation`) replaces this with stable IDs, typed targets (local folder, saved connection plus relative path, unresolved legacy), a transactional v2 store, the bounded folder query, captured invocation context, activation modes, an I/O-free pick-only mode (task 5.6) and the shared connection path. This change builds only on those final contracts. `favorite-places` (F3) plans a v3 that is written only when its content needs it.
- No known-folder support exists anywhere. `helm-platform/src/paths.rs` resolves `data_dir` from `HOME`, `XDG_DATA_HOME` and `LOCALAPPDATA` and deliberately avoids the `directories` family. `dirs` 6.0 is in `Cargo.lock` only through `tauri`, `wry` and `tray-icon`. `helm-platform` already depends on `libc` 0.2 and `windows` 0.61 with `Win32_UI_Shell` and `Win32_System_Com` enabled.
- No wall-clock calendar source exists in core: `helm_core::Clock` returns a monotonic `Instant` only. `chrono` and `iana-time-zone` appear only transitively (`trash`, `russh-sftp`). `workspace-find-redesign` (8a) needs local-zone calendar boundaries for date ranges and may introduce a seam first.
- `helm-core/src/name_filter.rs` already provides the quick filter's case-insensitive whole-name `*`/`?` matching (`glob_match`, no per-entry allocation). A `helm_vfs::DirEntry` carries `Metadata` (modification time, file type, hidden flag) straight from the listing stream, and `ListingStream` is a lazy iterator. `VfsProvider::metadata` answers single-path probes. `VPath::from_os_path` keeps non-UTF-8 segments and rejects `.`, `..` and, today, UNC paths.
- `file.mkdir` takes `NameArgs` and submits one `JobRequest::Mkdir` under the active tab. The local provider uses `create_dir`, never `create_dir_all`. The operation engine's worker count is configurable (default one), so jobs submitted together have no ordering guarantee. Confirmation uses `CoreError::ConfirmationRequired` plus a `confirmed` re-dispatch that no chord may carry, and the TUI asks y/n.
- The listing-deadline policy shows the slow indicator after 500 ms of no progress and stalls after 1 s (local) or 5 s (network). Elapsed time alone never fails an enumeration.
- The `helm-cli workspace` directives (`exec <id> <json>`, `query-api <json>`, `query path <side>`) and the isolated-environment helpers in `apps/helm-cli/tests/hotlist_persistence.rs` (`env_clear` plus `HOME`, `XDG_*`, `LOCALAPPDATA`) plus `helm_testkit::env::scoped_var` already let product loops control environment and home folders.

## Goals / Non-Goals

**Goals:** a closed, validated template grammar that stays portable across machines; resolution only on open or explicit preview; what the user saw is where they go; typed failures that leave panes unchanged; bounded I/O with counters; missing-folder creation only through New folder with confirmation; the same contract for activation, pick-only (F1), alias expansion (F4) and per-favorite bindings (F2).

**Non-goals (design level):** caching resolutions across activations, background re-resolution, resolving dynamic targets for search ranking, new operation-engine job kinds, and new crates. Product non-goals are listed in the proposal.

## Decisions

### 1. A dynamic target is an explicit variant, never inferred

Add `Template { template }` for local targets and `RemoteTemplate { connection_id, template }` beside 8b's target variants. An ordinary path is never scanned for tokens. Windows installs create real folders named `{GUID}`, and `$Recycle.Bin` and `100%` are ordinary names. The editor's target type (Folder or Dynamic) and the CLI argument variant choose the kind explicitly. Add current always saves a literal folder.

*Alternative:* detect `{` in any saved path. Rejected because it silently changes the meaning of existing favorites and real folder names.

### 2. One closed `{…}` grammar parsed once into a typed template

| Token | Placement | Class | Resolves to |
| --- | --- | --- | --- |
| `{yyyy}` `{mm}` `{dd}` `{yyyy-mm}` `{yyyy-mm-dd}` | any segment, also inside text | no-I/O | local calendar date snapshot, zero-padded |
| `{home}` `{desktop}` `{documents}` `{downloads}` | whole first segment | no-I/O | platform known folder (Decision 8) |
| `{env:NAME}` | anywhere | no-I/O | environment value, joined as OS string |
| `{repo}` | whole first segment | file-system | nearest ancestor-or-self with `.git` (Decision 7) |
| `{newest:PATTERN}` | whole last segment, at most once | file-system | newest matching child folder (Decision 6) |
| `{{` `}}` | anywhere | none | literal brace |

The rules are: at most one base token; a template must start with a base token, `{env:…}` or an absolute literal path; no literal `.`/`..`; lowercase, case-sensitive names; bounds of 4,096 bytes, 32 tokens, 128-byte names and 255-byte patterns. The core parser returns a typed template (segments of literal and token parts with byte offsets) or a typed error with offset and suggestion (`{YYYY}` suggests `{yyyy}`, which also avoids confusing `{MM}` month with minutes). The store keeps the canonical text and caches the parsed form with the record. Search matches that text, and activation never reparses. Use `/` as the separator for portability. On Windows the shared parser also accepts `\`.

`@` means nothing inside a template, and `favorite-alias-paths` (F4) owns `@alias` only in typed path input. The two grammars cannot collide because templates are stored target values, not typed paths. A consumer that resolves a favorite by alias receives this change's resolved destination and then appends its sub-path.

*Alternatives:* `strftime`-style `%Y/%m` (rejected: collides with Windows `%VAR%` and is harder to read); tokens allowed anywhere (rejected: `{documents}` mid-path has no meaning and errors would only surface at open time).

### 3. Environment variables have one stored form and native input

Stored templates use only `{env:NAME}`, and `%` and `$` stay literal, so a file parses the same way on every OS and portability depends only on which variables are defined. The editor and `helm-cli` convert the current platform's native input forms (`%NAME%` on Windows, `$NAME` and `${NAME}` on POSIX) to canonical form by default. The canonical text and a preview are shown before saving, and `native_variables = "literal"` keeps the text unchanged. A variable that is undefined on the saving machine warns but does not block saving: the point is that it may exist on another machine. Lookup uses `std::env::var_os`, which follows the platform's case rules. Values are joined as `OsString`, so non-UTF-8 values stay lossless until the shared parser builds the path. Bounds: 32,767-byte values and a 32,768-byte resolved path.

*Alternatives:* storing native per-platform syntax (rejected: the same file would parse differently on Windows and Linux, and `$`/`%` are legal in names); recognizing `%NAME%`, `$NAME` and `${NAME}` everywhere with `%%`/`$$` escapes (rejected: three syntaxes plus two escape rules for one feature).

### 4. Resolution classes decide when I/O may happen

Folder queries (open, search, filter, page) carry dynamic records as `{template, class}` and never call the resolver. This keeps 8b's warm-search contract and its 100/50 ms goals intact. The **no-I/O class** (date, known folders, environment) performs no listing, metadata or network I/O. Known-folder lookup passes `KF_FLAG_DONT_VERIFY` on Windows, so it does not probe for existence. The **file-system class** (`{newest:…}`, `{repo}`) runs only on activation, an explicit resolve request (Show target), or a pick-only caller that sets `allow_filesystem`.

The resolver takes one context snapshot under the workspace lock: captured folder route and generation, requested mode, and the date from the injected calendar. It then releases the lock, performs provider I/O on a worker as 8b's completion does, and delivers `{generation, result}`. Only the navigation step takes the lock again, after validating the capture. Each invocation keeps one in-flight resolution, and a newer request cancels the older one through the listing cancellation path. Slow and stalled states come from the listing-deadline policy, so there is no elapsed-time failure, and the user can always cancel.

*Alternative:* resolving every visible dynamic row while searching so paths display inline. Rejected: it would make warm search depend on environment, registry and file-system calls (P1) and would conflict with "resolved when opened".

### 5. What you saw is where you go

The picker and TUI send the displayed resolved destination as `expected` with `hotlist.go`. Activation always re-resolves from a fresh snapshot. If the result differs (midnight passed, a newer build folder appeared, a variable changed), activation returns `ResolutionChanged { resolution }`, does not navigate, and the frontend updates the detail. If nothing was displayed (a no-I/O row activated before its preview arrived, or a file-system row opened directly), activation resolves and navigates in one step, and the outcome reports template and destination. On success the concrete folder goes to 8b's shared activation. Every mode, same-folder no-op and stale-target rule is unchanged. The recents list records the concrete folder. Results are never deduplicated against a dynamic favorite by resolved path.

*Alternatives:* opening the previewed path without re-resolving (rejected: a picker left open past midnight silently opens yesterday's folder without re-checking); always re-resolving silently (rejected: the user can land somewhere other than what was displayed).

### 6. Newest child is a streaming reducer over one listing

Resolve the parent (the template minus its last segment), call `list` once, and fold the stream with O(1) state: the best `(mtime, name)` so far plus counters for examined entries and entries skipped for missing metadata. Only entries whose listing type is a folder are candidates. A symlink counts only if the provider already reports it as a folder, and no per-entry `metadata` or follow probes are made. Names are casefolded once into a reusable buffer and matched with the existing `name_filter::glob_match`. Names starting with `.` and provider-hidden entries are excluded unless the pattern starts with `.`, following the shell convention, so no extra flag is needed. Ties go to the greater name in code-point order, which is deterministic and favors date- or number-suffixed names. Stop with `TooManyEntries` after 100,000 entries (the canonical stress-fixture size) rather than return a winner that might be wrong. Local providers only.

*Alternatives:* materializing and sorting the listing (rejected: O(n) memory and allocation for a single maximum); returning the best candidate when the cap is hit (rejected: silently wrong).

### 7. Repository root is an ancestor walk with single-path probes

Starting at the captured folder, probe `<dir>/.git` with `VfsProvider::metadata` (one request per level), move to the lexical parent, and stop at the first hit, the provider or mount root, or 64 levels. Both a `.git` folder and a `.git` file (worktrees, submodules) count, and the file is never read. Paths are logical: no canonicalization, consistent with 8b. Routes on remote, archive or virtual providers return `UnsupportedLocation`. OS-mounted network shares served by the local provider are allowed, bounded by the same walk and the stalled indicator.

*Alternatives:* running `git rev-parse --show-toplevel` (rejected: favorites never run commands, git may be absent, and process spawn cost); parsing `gitdir:` files (unnecessary to find the root).

### 8. Platform seams without new crates

- **Known folders:** add `helm_platform::known_folders` (the only crate allowed `cfg(target_os)`). On Windows, call `SHGetKnownFolderPath(FOLDERID_Profile | Desktop | Documents | Downloads, KF_FLAG_DONT_VERIFY)` and free the result with `CoTaskMemFree`, using features that are already enabled. Redirected folders, including UNC, therefore follow the machine; UNC works only if the shared path parser supports it after 8b, and otherwise it is a typed invalid-resolved-path error. On Linux, `{home}` is `$HOME` (unset or empty returns a typed error). The other tokens read `$XDG_CONFIG_HOME/user-dirs.dirs` (default `$HOME/.config`, file capped at 64 KiB) and accept only the format's quoted `"$HOME/…"` or absolute values; otherwise they fall back to `$HOME/Desktop`, `$HOME/Documents` and `$HOME/Downloads`. On macOS they are fixed `$HOME` subfolders.
- **Local date:** reuse 8a's local-zone calendar seam if it has landed. Otherwise add `helm_platform::local_date()`: `libc::localtime_r` on Unix, which honors `TZ`, and `GetLocalTime` on Windows through the `Win32_System_SystemInformation` feature of the existing `windows` dependency. Both return `(year, month, day)`, and failure is typed.
- **Injection:** core takes `EnvLookup`, `KnownFolders` and `LocalCalendar` seams with native defaults. `helm-testkit` provides fakes that count calls, and `helm-cli` dev fixtures add `--fixed-local-date YYYY-MM-DD`. Environment and home folders are injected through the process environment, as today.

*Alternatives:* a direct `dirs` dependency (rejected: `paths.rs` policy, and on Windows it wraps the same API); direct `chrono` with the `clock` feature (rejected: a new direct dependency for three integers under docs/tech-stack.md; revisit only if 8a already adopted it).

### 9. Missing folders: a plan from core, creation through New folder

Resolution never creates anything. When activation's local validation reports that the folder does not exist, core probes upward (at most 8 `metadata` calls) for the nearest existing ancestor and returns `MissingFolder { resolved, existing_ancestor, missing: [..≤8], creatable }`. It is creatable only if every missing segment comes from literal or date parts of the template, the target is local, and there is no `{newest:…}`. The template tells core which segments came from which part.

`hotlist.create_missing_folder { id, expected, capture, confirmed }` re-resolves and compares with `expected`, then returns `ConfirmationRequired` unless `confirmed`. When confirmed, it submits one ordinary `JobRequest::Mkdir` for the first missing segment and submits the next only after the previous job succeeds. Core tracks the chain against job completion events, so each folder has normal queue rows and normal Undo. After the last segment succeeds, the captured target is validated and opened. A stale capture is reported, never retargeted, and a failure stops the chain with the list of created segments. The desktop reuses the New folder prompt (`keys/namePrompt.ts` flow) in a read-only create-missing form. The TUI reuses its name-prompt and y/n confirmation, and the CLI passes `confirmed: true`.

*Alternatives:* `create_dir_all` during resolution (rejected: silent creation with no queue or Undo); a new chained ops job (rejected: a new job kind and new Undo semantics for one flow); submitting all `Mkdir` jobs at once (rejected: parallel workers give no ordering).

### 10. Pick-only, siblings and remote scope

8b's pick-only stays I/O-free. For a no-I/O dynamic favorite it returns the concrete destination. For the file-system class it returns `NeedsResolution { template }` unless the caller passes `allow_filesystem`, which runs Decision 4's bounded path and still changes no workspace state. `favorites-as-destinations` (F1) fills its field with the concrete path, so the pre-flight shows a real destination. Per-favorite bindings from `favorites-quick-access` (F2) call the same activation. A remote dynamic target allows only date tokens and literal text, using the client's local date. It resolves without connecting and then enters 8b's remote activation and recovery. Base tokens, `{env:…}`, `{repo}` and `{newest:…}` are local only (typed `LocalOnlyToken` at save) because they describe the local machine, or they need remote listings that pick-only must not start. Remote newest-child and remote missing-folder creation are deferred.

### 11. Store encoding and version gate

The illustrative encoding follows 8b's frozen target table: `target = { kind = "template", template = "{documents}/Reports/{yyyy}/{mm}" }` and `target = { kind = "remote_template", connection = "<id>", template = "/var/log/app/{yyyy-mm-dd}" }`. The dynamic-target schema version is the next integer after the version in effect when this change lands: v4 if `favorite-places`' v3 has landed as planned, otherwise v3. Task 1.2 freezes it. Versions are cumulative, and the store publishes the lowest version its content needs, so removing the last dynamic target lowers it again. The first raise writes an exclusive recoverable backup under 8b's transaction lock. Older builds hit 8b's typed `UnsupportedVersion`, which is the "reject clearly" path.

*Alternative:* a `requires = [...]` feature list. Rejected: builds from before this change would report an unknown field rather than a clear version error.

## Risks / Trade-offs

- [Search cannot find `2026` inside `{yyyy}`] → Matching uses label, alias, group and template text only (documented), and the detail shows the resolved path on highlight or Show target.
- [Slow network-redirected folders or huge parents stall resolution] → Off-lock worker, stalled indicator, cancel, 100,000-entry cap and 64-level walk; search never waits on them.
- [Local date or zone misconfigured] → Typed error when the date cannot be read, no UTC fallback, and the documented local-zone rule. Tests inject dates, including the Dec 31 → Jan 1 boundary.
- [Native conversion turns a POSIX `$name` folder into a variable] → The preview shows canonical text and the undefined warning before Save; keep-literal is one explicit choice.
- [A typo'd template creates the wrong folders] → Only literal and date segments, at most 8, a full-path confirmation, normal Undo, and never base folders.
- [A hand-edited bad template blocks mutation of the whole store] → The typed error names the record and offset, docs cover repair, and last valid favorites stay usable per 8b.
- [Store version collides with a sibling extension] → One cumulative number frozen in task 1.2 with `favorite-places`, and a shared lowest-needed-version rule.
- [Untrusted data from `favorites-import-export` or `project-places` contains tokens] → The same validation applies, nothing executes, and environment values only become path text. Those changes own their trust rules.

## Migration Plan

1. After 8b and order 9 sync, reconcile 8b's target encoding, pick-only and activation types, API version mechanism and 8a's calendar seam. Freeze the schema version with `favorite-places`.
2. Land the parser, validation and the store gate first, with backup and old-version rejection tests. Stores without dynamic targets are untouched.
3. Land the resolver, activation, API, CLI loops, desktop, TUI and docs together, in one coordinated wire bump.
4. Rollback: remove dynamic favorites in the new build (the file returns to the lower version), or restore the backup written at the first raise. An older build reports the unsupported version and never rewrites the file.

## Open Questions

- Whether 8a has landed a local-zone calendar seam decides only which side of Decision 8 is implemented. The behavior and tasks are the same either way.
- Relative date offsets and ISO week tokens can be added later as new tokens under a later version bump, without changing this grammar.

## Verification

Core counters (no wall-clock assertions):
- zero resolver, environment, known-folder and provider calls for picker open, search and paging over 1,000 favorites that include both classes;
- zero provider calls for no-I/O resolution;
- exactly one `list` and zero `metadata` calls for `{newest:…}`;
- at most 64 `metadata` calls for `{repo}` and at most 8 for missing-ancestor probes;
- exactly N `Mkdir` jobs, in order, for N confirmed segments.

Grammar tests cover every token, placement and bound, escapes, wrong case, GUID literals, native conversion on both platform families, non-UTF-8 environment values (Unix) and date snapshot atomicity at midnight.

The CLI product loop uses isolated environment and home, a fixed local date and FakeVfs or temporary trees. It asserts `query path` after `hotlist.go`, resolution changed, typed errors with unchanged panes, confirmation-required, created folders and Undo, remote date pick-only with no connection attempt, and old-version rejection.

Native desktop and TUI checks prove the detail, Show target, error, create and manager flows. A benchmark records `{newest:*}` over the 100k-entry fixture (target: within the 150 ms warm enumerate budget plus matching) without adding a CI gate.
