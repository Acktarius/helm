# 0217. Search local folders with native reads, and announce hits instead of being asked

- **Status**: Accepted
- **Date**: 2026-12-24
- **Area**: Find / Local Provider / Desktop
- **Related**: ADR-0004, ADR-0010, ADR-0041, ADR-0166, ADR-0171, ADR-0215

## Context

A name search in 100,000 files took the core about 70 ms and the desktop app 430 ms. In a text search the app needed almost twice as long as the core.

- The core built a complete listing entry, with its path and texts, for every file, also for the ones that do not match.
- Every folder and file was opened by its full path, which Windows walks from the drive down each time.
- The app asked for news on a timer, so a search that was finished waited to be noticed. Then it built all rows again for each answer.

## Decision

1. **On Windows, a search of a plain local folder reads it natively.** `helm-platform::find_fast` hands over names, sizes and flags straight from the buffer Windows filled. Only a hit becomes an entry. Subfolders and files are opened relative to their open parent folder, and subfolders are searched while the rest of the parent is still being read.
2. **The provider says where that is allowed.** `VfsProvider::is_direct_local_subtree` is true only when nothing else, like an archive or a remote place, is mounted below. Everything else, and any folder whose first read fails, goes through the provider as before. So does a file that cannot be opened: the provider names the reason.
3. **Both ways must find the same.** A test runs both over one real folder tree with links, locked, hidden and empty files, ignore rules and text across buffer borders, and compares hits, order, skipped items and counts.
4. **The core announces a search that has news** with `Event::FindUpdated { session, generation }`. Like the other events (ADR-0010) it carries no results: a frontend that misses one asks again. The timer stays as the fallback.
5. **Literal text is found with `memchr`**, which was already in the build through other crates.
6. **Each file goes to the next free worker, and folders are found while files are read.** A worker that took eight files at once made everything after them wait: the same search took 0.34 s instead of about 0.26 s. Subfolders are numbered as soon as the folders before them are listed. Hits still appear in walk order.

## Alternatives considered

- **Reading the drive's file table directly**, like Everything does. It needs administrator rights and a running service. ADR-0166 already covers using such an index when it is there.
- **Sending the hits or rows with the event.** Tried and measured: no faster than asking once, and it creates state that only that channel has.
- **Asking more often.** It costs time in every search and still waits half a period on average.
- **Skipping files by the size in the listing.** Windows updates that size late, so a file that was just written would be missed.

## Consequences

### Positive

- The core needs about 50 ms for the names of 100,000 files, the app about 145 ms. Numbers: [`performance-plan.md`](../performance-plan.md) § 1.9.

### Negative

- There are two ways to search a folder on Windows. The comparison test is what keeps them equal.
- A folder that is renamed, or a file that grows, in the moment between listing and reading may be searched in its earlier state.

### Neutral

- `helm-api` gains one event. Linux and macOS search as before.
