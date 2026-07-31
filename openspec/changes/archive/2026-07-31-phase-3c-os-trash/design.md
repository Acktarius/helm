## Context

Permanent delete is a queued `JobRequest::Delete` over `VfsProvider::delete`.
Recoverable delete is an OS concern (freedesktop Trash, Recycle Bin, macOS Trash)
owned by `helm-platform` per ARCHITECTURE §5.5. Keymap and registry contracts
forbid F8/Delete and any `file.trash` id until that platform surface exists.

Brainstorm decisions (`.forge/sessions/…/brainstorm/decisions.md`): OS trash only
(no pane); thin queued job; fail-closed; CLI `trash` for P2.

## Goals / Non-Goals

**Goals:**

- Portable `Trash` port with real backends + `FakeTrash` for recoverability tests.
- Thin trash jobs in the operation engine, visible in the existing queue UI.
- `file.trash` + F8/Delete; Shift+Delete remains permanent.
- `helm-cli trash` drives the same path.
- Trash refusal never becomes permanent delete.

**Non-Goals:**

- Trash-as-directory VFS provider / restore UI.
- Fast paths; Shift+F4.
- Auto-fallback to permanent delete.

## Decisions

### 1. Platform owns trash; engine orchestrates

`helm-platform` exposes `Trash::move_to_trash(path) -> Result`. cfg backends for
Linux/Windows/macOS; tests inject `FakeTrash` that records moves and can restore.

The engine accepts `JobRequest::Trash { targets }`, plans one item per target,
resolves each VPath to an OS path, and calls the trash port. It MUST NOT call
`VfsProvider::delete` for trash items.

*Alternative — shell/CLI call platform directly:* rejected (no queue visibility, P2 gap).

*Alternative — fake in-tree `.Trash` via VFS:* rejected (not OS-recoverable).

### 2. Thin job, not a byte-copy

Trash items have no byte progress; item counts still drive the strip. Pause/cancel
between items is enough. Journal records the trash job like other jobs.

### 3. Fail closed

If the platform reports unsupported, permission denied, or missing trash:
record an item failure with an actionable message that names Shift+Delete for
permanent removal. Never downgrade to `VfsProvider::delete`.

### 4. Wire and commands

- New submission / request variant for trash (snapshot-guarded).
- Registry id `file.trash` (title must not say “permanent”).
- Default bindings: F8, Delete → `file.trash`; Shift+Delete → `file.delete_permanent`.
- Remove structural tests that assert trash absence.

### 5. Exception to “every operation goes through the VFS”

Trash is filesystem mutation that the OS trash API owns. The operation-engine
requirement that every operation goes through the VFS is amended: trash items
MUST go through the platform trash port; permanent delete remains VFS-only.

## Risks / Trade-offs

- **Three-OS matrix** — FakeTrash gates CI; real backends need at least smoke or
  documented cfg stubs that fail closed on CI images without a desktop trash.
- **Path resolution** — VPath → OS path must use the same mount table as other
  writes; wrong mount ⇒ actionable failure, not a wrong delete.
- **Network mounts** — often cannot trash; fail closed is correct but noisy until
  UX softens messages.

## Migration

No migration. Flip bindings and specs in the same change. Users who pressed F8
and got nothing will suddenly trash — intentional TC alignment.
