## Why

Opening a large folder on a cold disk is slow on Windows: after a full guest cache eviction, `helm-cli ls S:\archive` (135,318 entries) took 5.7–7.6 s, while a bulk directory query on the same folder took 0.67 s. The desktop hides rows until the listing completes (ADR-0144), so the whole enumeration time is spent on a "Reading folder…" state. The cost is the small chunks the standard directory reader requests, each of which waits on its own disk read; measurements are in the Forge session brainstorm notes.

## What Changes

- On Windows, the local provider lists a directory with bulk directory queries into a 1 MiB buffer (about 23 queries for S:\archive instead of thousands), without 8.3 names and without any per-entry metadata request.
- Entries keep exactly today's classification: names, file type (symlink by the name-surrogate reparse rule, target kind still resolved), hidden flag, size and modification time.
- If a filesystem refuses the bulk query, that directory is listed with today's entry-by-entry reader.
- A path that cannot be opened is still reported synchronously; streaming, the worker pool and cancellation are unchanged.
- Unix behavior is unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `local-provider`: Windows directory listing reads entries in bulk, with result parity and a fallback for filesystems that refuse the bulk query.

## Impact

- `crates/helm-platform`: new Windows directory reader (uses the existing `windows` crate features; no new dependency).
- `crates/helm-vfs/src/local.rs`: Windows `list` path maps bulk records to `DirEntry`; fallback to `std::fs::read_dir`.
- All frontends (desktop, TUI, CLI) benefit through `LocalProvider::list`; no `helm-api` shape, keymap or frontend change.
- Evidence: cold/warm benchmark of `S:\archive` before and after, `helm-cli ls` product loop.

## Decision record

This change is recorded as ADR-0163 (docs/adr/0163-read-windows-directories-with-bulk-by-handle-queries.md).
