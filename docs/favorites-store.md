# Favorites storage

Favorites remain in `data_dir()/hotlist.toml`. Desktop/TUI `HELM_HOTLIST_FILE`
and CLI `--hotlist-store` select the same typed store; the override is an
explicit file path, with the existing frontend path-resolution rules. A missing
file means an empty collection. Reading it creates neither a file nor a parent
directory. A configured malformed or inaccessible file reports its path and
cause. Desktop keeps the last valid cached page and disables writes until a
successful refresh; CLI startup reports the typed error.

The checked [example](../crates/helm-core/hotlist.toml.example) shows version 2.
`version` and nonnegative numeric `revision` are required. Ordered `group` and
`favorite` arrays default empty. Unknown document/record/target fields are
rejected. Records carry opaque stable `id`, display `name`, typed `target`, and
optional `group_id`, `alias` and `quick_key`. Labels may repeat. Aliases and group
names are unique after Unicode lowercase comparison. Quick keys are unique
slots 1–9; assigning one identifies the saved record across sorting/filtering.
Group deletion leaves its favorites ungrouped. Every mutation changes shortcut
metadata only, never a destination folder's name or contents.

| Field | Bound |
| --- | --- |
| File | 16 MiB |
| Favorites / groups | 10,000 / 256 |
| Name / group name | 256 UTF-8 bytes, nonblank, no control characters |
| Alias | 64 UTF-8 bytes, nonblank, no control characters |
| ID | 128 ASCII bytes, letters/digits/hyphen/underscore |
| Encoded target | 64 KiB of JSON target encoding |
| Page | 50 by default, 200 maximum; excessive requests fail |

`local` targets hold exact VPath components, preserving case. Text components
use `kind = "text", value = "…"`. Non-UTF-8 Unix names use `kind = "native",
encoding = "unix-bytes", hex = "…"`; unpaired Windows UTF-16 uses
`encoding = "windows-utf16le"` and hexadecimal little-endian bytes. Such native
encodings are accepted on their own OS, and never recovered by parsing a lossy
display path. Empty, separator, NUL and traversal components are refused.

`saved_connection` targets hold `connection_id` and a slash-separated
`relative_path` within that connection's provider root, without leading slash,
empty internal components, backslash or traversal. They contain neither
credentials nor transient mount identity. Copied SFTP/SMB addresses encode
URI-sensitive names and path components, so pasting them into explicit folder
navigation preserves the exact typed target. `unresolved_legacy` retains an old
path and repair reason when migration cannot recover a durable identity; it
also retains potentially mounted archive paths for repair rather than guessing
that their displayed path is a physical folder. It
cannot be added as a new shortcut. Repair edits its target while retaining its
record ID.

Versionless files are explicitly treated as version 1. Migration rechecks the
complete document under an OS writer lock, validates all entries, then writes
an exclusive `<file>.v1.bak` containing the original bytes before atomically
publishing v2. Legacy name/path/order and separate same-target aliases survive;
new IDs are persisted once. Duplicate legacy names and unsupported future
versions are refused without modifying the original. If replacement fails,
the original and rollback backup remain. A retry reuses a byte-identical
backup; a different pre-existing backup is preserved and causes an error.

To roll back, close every writer, keep the v2 file elsewhere, then restore the
`.v1.bak` to the original path before opening an older Helm build. Older v1
builds reject v2. Metadata added after migration is absent from the v1 backup;
keep the v2 copy if it will be needed again. Destination folders are unaffected.

Transactions reload under a persistent `<file>.lock` OS lock. The wait is
bounded to 500 ms and desktop performs it outside the workspace mutex. The OS
releases locks after process exit; Helm does not steal locks by age or unlink a
live lock inode. Each writer creates its own exclusive PID/sequence temporary
sibling, writes and synchronizes it, closes it, then atomically replaces the
destination. Failed writes remove only their own temporary file. Unrelated
stale temporaries are ignored as data and left intact.

API revision tokens include the numeric counter and a hash of validated typed
content, so manual edits that omit a counter increment still invalidate an
editor. Explicit edit/remove/reorder/group/Undo operations require the token
the caller read. A same-target Add returns the existing ID without renaming or
reordering it. Undo retains one metadata snapshot in workspace memory and
requires its resulting revision, refusing intervening external writes.

Cached queries never reopen storage. Hosts can perform a cheap metadata
invalidation check outside their workspace lock and reload when it changes;
explicit Refresh rereads contents to support repairs and unusual external
tools that preserve file timestamps. A refresh pairs contents with metadata
from the same opened file. Delayed write/refresh responses cannot rewind newer
live state. API crate 0.2.0 changes Hotlist from a complete name/path array to a
bounded ID/target/revision page; bundled consumers and schema are updated
together, with no separate transport-version negotiation added.

The desktop observes metadata once per second through the bridge, outside the
workspace mutex, and emits `helm://favorites` with no store payload. Consumers
re-query bounded windows; a dirty editor retains its original revision and
draft until an explicit reload/compare. CLI and other hosts can call
`hotlist.refresh`. `Favorite` reads one ID and Hotlist's optional text filter
keeps distinct legacy records even when the combined navigation search merges
their typed destination. Search action hints come from `FolderSearch.bindings`;
the global Favorites entrance continues to use the user's live keymap.
