# 0219. Never download online-only cloud files unasked

- **Status**: Accepted
- **Date**: 2026-12-26
- **Area**: helm-platform / helm-vfs / helm-core
- **Related**: ADR-0217, [cloud-storage-access](../../openspec/changes/cloud-storage-access/proposal.md)

## Context

OneDrive, iCloud Drive and Dropbox can keep a file online only: it is listed with its name and size, and the first read downloads it. Quick View, searching inside files and comparing by content read files nobody asked to open. Moving the cursor through such a folder, or one search over it, could download all of it.

## Decision

1. **`VfsProvider::is_online_only(path)` answers whether reading a file would download it.** Every reader that acts without being asked calls it right before the read, and skips the file. A file that is freed up after it was listed is therefore noticed too.
2. **The answer comes from the operating system's own marks**: on Windows the attributes offline, recall on open and recall on data access; on macOS the dataless flag. Windows is asked for the entry in its folder, because opening a file can already recall it. Linux has no such mark and always answers no.
3. **A skip is always visible.** Quick View says the file is online only. Search counts it (`skipped_online_only`), names it with the reason `online_only`, and is then not complete. Compare by content lists the file as unreadable, with the reason, so it never counts as equal and never lets a mirror delete.
4. **What the user asks for goes ahead**: viewing with F3, opening, editing, copying, moving and packing download as before.
5. **Listing does not change.** Only readers ask, so opening a folder costs nothing more. The fast local search already has the attributes from the listing.

Thumbnails, image columns and the photo fields of Multi-Rename follow the same rule and stay empty.

## Alternatives considered

- **Carry the mark in every listing entry.** Needed once panels show it. For skipping alone it would touch every provider, and could be out of date when the read happens.
- **Turn recall off for Helm's worker threads.** Only macOS has that. Windows cannot be told so.

## Consequences

- A thumbnail that was skipped stays empty until Helm is restarted, or the file changes, also when the file was downloaded in between.
- Not included yet: marks in the panel, a question before F3 downloads, and the number of online-only files before a copy. They stay in cloud-storage-access.
- Checked with a file that carries the offline attribute, not yet with a real OneDrive or iCloud folder.
