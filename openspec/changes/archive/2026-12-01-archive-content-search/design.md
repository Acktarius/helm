## Context

See `proposal.md` — Why. Helm already has archive sniffing and read-only/read-write providers (`archive-provider`, ADR-0028), dynamic path-keyed mounts on a shared `MountTable`, and truthful content coverage reporting in `FindSession` (ADR-0041 / ADR-0118).

## Goals / Non-Goals

**Goals:**
- Keep default Find (`search_archives = false`) 100% unchanged in speed and behavior (zero archive sniffing overhead when off).
- Protect Find against zip bombs, deeply nested archives-in-archives, and corrupt/encrypted archives without panicking or exhausting RAM/CPU.
- Avoid leaking temporary archive mounts into the global `MountTable` during a walk; mount an archive only when the user explicitly jumps into or operates on a hit.

**Non-Goals:**
- Decrypting password-protected archives during Find (counted honestly as skipped encrypted archives).
- Indexing archive contents persistently across searches (no global index per ADR-0041).
- Searching inside arbitrary self-extracting `.exe` binaries (strict allowlisted extensions + magic sniff only).

## Decisions

1. **Ephemeral provider inspection during walk; persistent mount only on Jump/Feed.**
   - *Rationale:* A directory tree may contain thousands of `.zip`/`.jar` files. Opening a lightweight read handle per archive and dropping it immediately keeps `MountTable` clean and memory bounded. When a hit is emitted, its `VPath` uses the canonical mounted archive path (`/dir/app.zip/config/settings.json`); `find.jump` mounts `/dir/app.zip` (and any outer archives up to depth) on demand before positioning the cursor.

2. **Explicit decompression safety budgets.**
   - *Rationale:* Untrusted archives can advertise or expand to gigabytes from kilobytes. Defaults: `max_archive_depth = 2`, per-member content scan cap matching Find's existing content limit (or 16 MiB default), per-archive uncompressed scan cap (e.g., 128 MiB), and cancellation check every 64 KiB chunk. Any skipped/truncated/corrupt/encrypted archive increments explicit counters in `FindCoverage` so the UI never pretends coverage was 100%.

3. **Extension allowlist before magic sniff.**
   - *Rationale:* Sniffing magic bytes on every regular file in a 100k-file directory would kill Find speed. Only files matching the allowlisted archive extensions (`.zip`, `.tar`, `.tar.gz`, `.tgz`, `.7z`, and `.rar` when compiled) are sniffed; mismatched magic simply skips the file as non-archive without erroring.

## Risks / Trade-offs

- [`.tar.gz` and solid `.7z` archives require sequential decompression to reach later members] → Respect `find.stop` at every chunk boundary so stopping a search over a large solid `.7z` exits promptly; enforce per-archive scan cap to avoid stalling indefinitely.
- [Archive member paths inside `Feed to listbox` require mounting when the user later runs `F3` or `F5`] → `FindResults` ensures the containing archive chain is mounted on demand when reading/copying a fed archive hit, returning a clean error if the archive disappeared since the search.
