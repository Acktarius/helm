## Context

See proposal.md for motivation. Current state:

- Ctrl+D (`hotlist.go`) is the folder search. `Workspace::folder_search` (`crates/helm-core/src/workspace/folders.rs`) builds candidates from favorites, project places, recents, learned suggestions and open tabs, ranks them in `rank_folder_candidates`, and pages them as `FolderSearchWindow`.
- Recents live in `FolderVisits.recent` (`VecDeque<FavoriteTarget>`, cap `MAX_RECENT_FOLDERS = 200`). `FolderState::promote_successful_visits` moves a pending visit into recents once its enumeration completes, then hands it to `learn_successful_folder_visit` for suggestions. `clear_recent_folders`, `set_record_recent_folders` and `forget_recent_folder` mutate the list.
- Learned folders (ADR-0130) have a full store stack under `crates/helm-core/src/suggestions/`: lossless `SuggestionPath`, `classify_visit` eligibility with `VisitAdmission`, `WriteSchedule` debounce, `store_lock` cross-process lock, `atomic_file` publish, corrupt-file recovery and a background `helm-suggestions` thread. Its writer (≈1,400 lines) is specialised for decay, days, exclusions and settings transitions.
- Matching: `direct_rank` gives 0 exact, 1 prefix/segment, 2 substring; `subsequence` (class 3) runs only when nothing matches directly.
- Saved connections are cached in `folder_work.connections`; a `FavoriteTarget::SavedConnection` target already opens through `folders.open` and connects on activation.

## Goals / Non-Goals

**Goals:**
- Durable recents with the same privacy guardrails as learned folders, no I/O on navigation or typing, and correct behaviour with several Helm processes.
- Loose matches always visible, never above direct matches.
- Saved connections reachable by typing.

**Non-Goals:**
- Changing learned-folder ranking, the gate, or the suggestions store.
- Persisting remote or archive recents; drives as a source; a new key binding; file watching between processes.
- Frequency or time-based ranking of recents.

## Decisions

### D1. A separate `recent-folders.toml` store with a small purpose-built writer
Module `crates/helm-core/src/recent_folders/` with `store.rs` (v1 document, read/validate/write) and `writer.rs` (unsaved queue, debounced locked save, clear). Document:

```toml
version = 1
instance = "<random id, new on create/clear>"
[[folder]]
path = <SuggestionPath encoding>
seq = 412
```

Validation mirrors the suggestions store: size limit, unknown fields rejected, ≤200 records, no duplicate paths, local paths only, `seq` unique. Reused as-is: `SuggestionPath` (lossless local path), `classify_visit`/`VisitAdmission` (eligibility decided when the visit is admitted), `store_lock::acquire_store_lock`, `atomic_file`, `WriteSchedule` timings. Not reused: the suggestions writer — decay, day rollover, exclusion purge and settings-transition logic do not apply, and generalising it would put ADR-0131-gated code at risk.

Alternatives: extending `folder-suggestions.toml` (its lifetime is tied to the opt-in suggestions setting; format bump and gate churn); `session.toml` (processes overwrite each other; ADR-0130 rejected it for the same reason). Both rejected during brainstorm.

### D2. Merge rule and ordering
Each record carries `seq`. A save, under `recent-folders.toml.lock`: read the file; if it is missing or its `instance` differs from the one this process last read, drop the unsaved queue and forget which in-memory entries came from disk (A8); otherwise assign this process's unsaved visits, in visit order, `seq = max(file) + 1 …`, union by path (newest `seq` wins), apply pending forgets, keep the 200 highest `seq`, write atomically, then rebuild the in-memory list as: this session's ineligible in-memory visits interleaved by session order, plus the merged durable records by `seq`. The in-memory `VecDeque` stays the single list queries read; the writer only replaces it under the folder-state mutex. Queries never wait for disk.

To keep the rebuild simple, the in-memory list tracks, per entry, whether it is durable. Ineligible entries keep their session position relative to each other; durable entries follow merged `seq`. When both kinds exist the list is ordered by a per-process visit counter for session entries and by `seq` for restored entries, with session entries newer than every restored entry (they happened after start).

### D3. Lifetime and threads
The workspace attaches the recent-folders writer at open, using the same data directory and attach options as suggestions (tests inject a temp dir and a stepped clock). Startup load happens on attach, before the first query. Saves run on the existing idle/background tick (`helm-suggestions` thread pattern: debounce 5 s, forced save 30 s, final save on drop/flush). `helm-cli` processes flush on exit so the product loop is deterministic.

### D4. Clear, off and forget
`folders.recent_clear` and `record_recent_folders = false` clear memory and the queue immediately, then delete the file, its temp sibling and the corrupt-recovery sibling under the lock and return a typed outcome (`deleted`, `absent`, `failed { path, message }`). The next create writes a fresh `instance`. Forget/never-suggest call `forget_recent_folder`, which now also queues a forget for the durable store applied at the next save. The settings transition path for `record_recent_folders` is extended next to `apply_suggestion_settings_transition`.

### D5. Recovery and diagnostics
Invalid current-version file → renamed to the corrupt sibling, start empty, report once through the same store-diagnostics path the suggestions store uses for Config diagnostics. Newer `version` → not loaded, writer inactive for the session (never overwrites), reported once.

### D6. Match classes
`direct_rank` unchanged for classes 0–2. New `loose_rank(fields, words) -> Option<u8>`: 3 when every word subsequence-matches some field with its first matched character at index 0 or after `/ \ space - _`; 4 when every word subsequence-matches some field otherwise. `rank` becomes `direct_rank(..).or_else(|| loose_rank(..))` for navigation; destination mode keeps `direct_rank` only. The `direct_exists` short-circuit is removed. The ordering key tuple is unchanged, so class dominates as before.

Gate safety: the folder-suggestions evaluator measures last-segment prefix cost, which is class 1 and unaffected. The CLI gate test must reproduce the recorded result unchanged; if it does not, stop and report (ADR-0131).

### D7. Saved-connection candidates
Inside `folder_search`, for All with non-empty text and navigation mode only, add one candidate per cached saved connection: target `FavoriteTarget::SavedConnection { connection_id, path: <saved root> }` (the same shape a favorite uses), name = nickname, fields = nickname, host, share. Source rank 4 (after open tabs). Dedup by typed target merges it into an existing favorite/recent row and sets the observation. New additive `FolderSearchRow.connection: Option<FolderConnectionObservation { kind, connected }>` (serde default, skipped when none) — schema snapshot updated. The quick menu builder ignores connection candidates.

### D8. Frontends
Desktop picker and TUI picker render a small "connection" label when `connection` is present; no new filter. Config UI updates the recent-folders switch description and adds the store to diagnostics; settings search keywords added. helm-cli already prints folder JSON; it gains the field automatically and its clear-recent output prints the outcome.

## Risks / Trade-offs

- [Privacy: recents now land on disk by default] → same eligibility rules as learned folders, path + order only, real deletion on Clear/off, documented in the setting description and user guide, new ADR.
- [Cross-process races] → single lock, instance check, merge-under-lock; tests with two writers on one temp dir.
- [Ranking change surprises users] → classes 0–2 keep exact order; loose matches only append; destination mode unchanged.
- [Gate test drift] → run it in group 2; stop on any change.
- [Picker latency with more candidates] → connections are few (cached list); recents cap unchanged at 200, so candidate count does not grow beyond today's 8b bound.

## Migration Plan

No data migration: the file is created on the first eligible save. Rollback = older Helm ignores the file (it never read it); the file can be deleted by Clear recent.
