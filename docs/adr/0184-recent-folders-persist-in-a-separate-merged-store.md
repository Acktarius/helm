# 0184. Recent folders persist in a separate, cross-process merged store; loose matches always rank below direct ones

- **Status**: Accepted
- **Date**: 2026-12-08
- **Area**: Folder navigation (`helm-core`, `helm-api`, `helm-cli`, `helm-desktop`, `helm-tui`)
- **Related**: [2026-12-08-go-to-search](../../openspec/changes/archive/2026-12-08-go-to-search/), [ADR-0130](0130-learned-folders-live-in-a-separate-core-owned-decayed-store.md), [ADR-0131](0131-a-learned-feature-default-is-bound-to-a-pre-registered-gate.md)

## Context

Roadmap R2 ("one fast Go to search") shipped as the Ctrl+D *Favorites & folders* search, but recents lived only in memory, loose matches were hidden whenever anything matched directly, and saved servers were unreachable unless also saved as favorites. The folder-suggestions gate (ADR-0131) measured that durable recency alone needs about 3.5× fewer keystrokes per jump than session-only recents. Several Helm processes (desktop, TUI, CLI) can be open at once and must not overwrite each other's visits.

## Decision

1. **A separate `recent-folders.toml`** beside `folder-suggestions.toml`, owned by `helm-core` (`recent_folders::{store, writer}`). Version 1 records carry a lossless `SuggestionPath` and a `seq`, with a random `instance` id that changes on create and clear. The cap is 200 records, unknown fields are rejected, and only local paths are kept.
2. **Eligibility is the learned-folders rule.** A visit is recorded on its local fixed drive, or on network or removable media only when that Include switch is on, and never when an exclusion matches. Ineligible visits stay in the session list only. The store is on by default behind one switch, `navigation.record_recent_folders`.
3. **Cross-process merge under the store lock.**
   - On each save the writer reads the file and assigns its unsaved visits `seq = max + 1…`, in visit order. It merges by path (newest `seq` wins), applies pending forgets, keeps the 200 newest records and writes the file atomically.
   - A changed `instance` (another process cleared the list) drops this process's unsaved queue instead of resurrecting cleared folders.
   - Queries read only the in-memory list and never wait for disk. Saves run on the existing `helm-suggestions` background thread (debounced, with a final save on flush). The CLI flushes on exit.
4. **Clear and off delete the files.** `folders.recent_clear`, and turning the switch off, delete the file, its corrupt copy and its temp siblings under the lock. Both return a typed `RecentFoldersCleared` outcome: deleted, absent, or the paths that remain. A corrupt file is renamed to `recent-folders.corrupt.toml`. A newer-version file is left untouched and the writer stays inactive. Both cases are reported through Config diagnostics.
5. **Loose matches always appear.** `direct_rank` (classes 0–2) is unchanged. `loose_rank` adds class 3 (every word is a word-start subsequence) and class 4 (any other subsequence). Classes 3 and 4 always rank below every direct match, and destination search stays direct-only.
6. **Saved connections are search candidates.** A non-empty All search adds one row per saved SFTP or SMB connection, matched on nickname, host or share. Its target is `FavoriteTarget::SavedConnection` at the saved root, and it carries a new additive `FolderSearchRow.connection { kind, connected }`. Searching never connects or lists. Rows merge by target with an existing favorite or recent row, and a non-favorite row takes the nickname.

## Alternatives considered

- **Extend `folder-suggestions.toml`**: rejected. Its lifetime is tied to the opt-in suggestions setting, and changing it would churn the ADR-0131-gated format.
- **Store recents in `session.toml`**: rejected. Processes overwrite each other there, the same reason ADR-0130 gave.
- **Generalise the suggestions writer**: rejected. Decay, day rollover and exclusion purge do not apply to recents, and the shared code would put gated behaviour at risk.
- **Show loose matches only when no direct match exists**: rejected. A typo hid the intended folder as soon as any unrelated folder matched directly.

## Consequences

### Positive
- Ctrl+D reaches folders from earlier sessions and from other open Helm windows, in the order they were visited.
- Clearing and turning off are explicit, report the files they kept, and work the same from the desktop, the TUI (clear only) and `helm-cli` (P2).
- Saved servers can be opened from search without first saving a favorite.

### Negative
- A second small store and writer to maintain beside the suggestions store.
- Loose matches lengthen result lists. Consumers that assumed "only direct hits" must check rank order instead, as the dynamic bench now does.
- In the TUI, folders opened while the first drive probe is still running are not saved, because their eligibility is unknown. Startup does not re-report files a failed delete left behind. Both are recorded follow-ups.
