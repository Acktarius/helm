## Context

Slice (i) landed path-keyed auto-mount, zip/tar/tar.gz R/W (rewrite-on-commit), Enter/leave, trash-as-member-delete, and fuzz for zip/tar. Pack (Alt+F5), 7z, and rar/`unrar` (R5) were deferred. Operation engine already has Copy/Move/Delete/Trash/Rename/Mkdir/CreateFile with conflict policy, journal, and cancel.

## Goals / Non-Goals

**Goals:**

- `JobRequest::Pack` creates a new zip/tar/tar.gz at a destination path from selected sources.
- `file.pack` + `Alt+F5` + helm-cli product loop.
- 7z read-only browse + unpack via ordinary copy.
- Rar read-only behind default-off `unrar` feature.
- Cancel-safe publish; conflict policy like copy.

**Non-Goals:**

- Extract wizards; encrypted archives; pack-as-7z/rar; writes into 7z/rar; move-into-pack; shelling out to system archive CLIs as the primary path.

## Decisions

1. **Dedicated Pack job** — not mount+copy orchestration. One journal entry, one cancel, atomic dest publish. Alternatives rejected: multi-step create/mount/copy (fragile); shell-out (P2/FakeVfs).

2. **Format from destination extension** — `.zip` / `.tar` / `.tar.gz` / `.tgz` only. Unknown extension fails before work. Matches TC name-prompt muscle memory (`NameArgs` like mkdir). Alternative: explicit format enum — more CLI-ergonomic but less TC-like.

3. **Dest = other pane cwd + name; sources = selection or cursor** — same shape as F5 for sources; name prompt like F7.

4. **ConflictPolicy on existing dest** — overwrite replaces whole archive atomically after successful pack. Reuses Phase 3 conflict UI/CLI.

5. **7z via `sevenz-rust`, read-only** — tech-stack; mutations Unsupported.

6. **Rar via `unrar` feature, default off** — R5 license isolation; without feature `.rar` not enterable with clear error. Alternative (on by default) rejected for FOSS/CI cleanliness.

7. **`ArchiveKind::{SevenZ, Rar}` always in enum** — sniff/provider for Rar only with feature; keep match exhaustiveness simple.

8. **Pack encode in helm-vfs helpers, orchestrated by helm-ops** — ops owns job lifecycle; vfs owns format bytes. Temp beside dest on parent provider → atomic replace (same spirit as ADR-0012 / archive rewrite-on-commit).

## Risks / Trade-offs

- [Risk] Large pack rewrites entire archive → Mitigation: progress by member bytes; cancel before publish; defer incremental zip for later.
- [Risk] `sevenz-rust` / `unrar` quality or panic surface → Mitigation: fuzz corpus; never-panic tests; typed errors on corrupt input.
- [Risk] Feature-flag drift (apps forget to enable unrar) → Mitigation: default off is intentional; document in running-helm; refuse clearly when off.
- [Risk] Pack of paths spanning mounts → Mitigation: all I/O via VFS; scan fails closed on unreadable sources.

## Migration Plan

- No migration of persisted jobs: new job kind only for new submits.
- Default builds unchanged for rar; enable `unrar` only where license allows.
- Rollback: revert change; zip/tar enter from slice (i) remains.

## Open Questions

None for this slice — wizards/encryption deferred by proposal.
