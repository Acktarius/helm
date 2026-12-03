## Decisions

Measure before choosing an engine. List trees with `git ls-tree -z --long <tree>` and read blobs through one long-lived `git cat-file --batch` process per open revision, both started without a shell. Record listing and read latency on a large repository on Windows. Consider `gix` only if this misses the listing budget, and record either outcome in an ADR.

Resolve the requested name with `git rev-parse --verify <name>^{commit}` when the route opens and keep the commit ID in the route, so a branch moving later does not change what the pane shows. Session restore reopens the same commit.

The provider reports capabilities read, list and metadata only. Entries carry size, mode and object ID. They carry no modification time: inventing one from the commit date would make unchanged files look newer in Directory Compare. Object IDs are exposed as an optional content identity on listing entries.

Directory Compare stays metadata-only. When both panes are revision trees of the same repository, files with equal names compare by content identity, and differing identities are marked on both sides because neither is newer. Revision against disk marks only unique entries and reports that content comparison needs Directory Sync. Directory Sync by content already reads bytes through the provider, so it works without changes.

Submodule entries (gitlinks) are non-enterable entries showing the recorded commit. LFS pointers are detected by their header and labelled. A missing object returns a typed unavailable error; Helm never fetches.

Long-lived `cat-file` processes close with their route and are capped per workspace.
