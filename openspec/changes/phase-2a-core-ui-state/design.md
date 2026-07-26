## Context

Phase 1 shipped a fast columnar listing engine with stable `EntryId`s, streaming
enumeration, and windowed queries. What it did not ship is any model of *using* a file
manager. `helm-core` today is five modules — `clock`, `dispatch`, `error`, `listing`,
`session` — and `ListingSession` is one directory's listing, deliberately fixed to its
path (`session.rs:441`). There is no workspace, pane, tab, cursor, selection, command
registry, or keymap code anywhere in the tree; `Command::Navigate` returns
`CoreError::Unsupported` with a test pinning that (`dispatch.rs:81`, `:332`).

The `helm-api` surface is three commands, one query, two events, addressed by rendered
path string — an ambiguity whose own doc comment names Phase 2 as the fix
(`dispatch.rs:107`). There is no error type on the wire. `ListingSession::events()` is
single-subscriber: a second call returns an already-disconnected receiver
(`session.rs:375`). `helm-platform` is 17 lines with a single `Unimplemented` variant.

Constraint that shapes everything below: **P2**. Every behavior here must be drivable
through `helm-cli` against a headless core, because 2B's desktop shell should be a
renderer over a proven API rather than the place this logic gets invented.

## Goals / Non-Goals

**Goals:**

- A workspace model matching Total Commander's structure — two pane columns, each with
  its own tab strip — with per-tab cursor, selection, history, sort, and filter.
- Navigation, selection, tab lifecycle, and quick filter reachable as named commands.
- A command registry and keymap layer that make the P3 keymap contract mechanically
  enforced rather than prose.
- An API addressed by opaque ids, with wire errors and tagged events, that stays
  transport-neutral so ADR-0004's remote-core topology stays open.
- Drive enumeration in `helm-platform`, fixing the per-call Windows probe.

**Non-Goals:**

- Tauri, SolidJS, design tokens, virtualized rendering, 60 fps measurement, Playwright,
  and the palette's presentation — all 2B.
- Session persistence across restart — 2B, because it needs that phase's config format.
- File operations F5–F8 (Phase 3), archives (Phase 4), remote (Phase 5).
- Locale-aware collation, deferred at Phase 1 and still deferred.

## Decisions

1. **Command identity is a string id in a registry; arguments are typed and schema'd.**
   Over a typed `Command` enum variant per command, and over a fully stringly-typed
   `execute(id, json)`. The deciding argument: a keymap TOML file can only hold a
   string, so strings exist at the edge under every option — an enum would pay that
   cost *and* carry roughly a hundred variants with a breaking API edit per command,
   while needing a parallel metadata table for the palette anyway. Fully stringly-typed
   would discard the mechanical guard ADR-0002 established.

2. **Snapshot the registry, including default bindings.** This is what makes decision 1
   pay for itself beyond ergonomics: snapshotting ids, argument schemas, *and* default
   bindings turns the P3 Total Commander compatibility contract into a CI gate. Changing
   a default binding fails until someone deliberately updates the snapshot — which is
   exactly the moment `ARCHITECTURE.md` §7.2's deviation table should gain a row. No
   other option gives P3 teeth.

3. **Navigation replaces the tab's `ListingSession`** rather than making sessions
   re-pointable. Immutability of a session's path is a deliberate Phase-1 property; a
   new session per navigation costs one enumeration that navigation was going to pay
   anyway, and `Drop` already cancels without joining (`session.rs:473`).

4. **Each pane column owns its own tab strip**, and cursor, selection, and history are
   per tab. This is TC's model and what `Ctrl+T`/`Ctrl+W` and per-pane `Alt+Down`
   history imply. Workspace-level tabs were rejected as contradicting both.

5. **The workspace owns one event bus** and republishes each tab's session events tagged
   with pane and tab. Rejected: making `ListingSession` multi-subscriber, which reopens
   a shipped Phase-1 design for what is a fan-out concern one layer up.

6. **API addressing moves from paths to opaque `PaneId`/`TabId`** — breaking, with the
   schema snapshot bumping in the same change per the regression contract. Path
   addressing cannot distinguish two tabs on the same directory, which is ordinary usage.

7. **Windows carry selection and cursor.** `Row.selected` and
   `WindowResult.cursor_index` mean a repaint is one round trip; separate queries would
   put a second IPC call on the scroll path, against P1. The listing table stays
   unaware of selection — it emits neutral defaults and the session layer decorates —
   so the engine keeps one job.

8. **Directory size (`Space`) is a cancellable background job.** A recursive walk is
   unbounded work; inline computation would let one keystroke hang a pane. It reports
   through the event bus and is cancelled when its tab navigates away.

9. **Drive enumeration moves to `helm-platform` behind a cache.**
   `MountTable::platform_local()` carries a TODO naming Phase 2 (`mount.rs:85`,
   `:91-93`), and its Windows path probes `A:`–`Z:` with `Path::exists()` on every
   call — a real defect on the drive-menu path, not just misplaced code.

10. **`ApiError` is introduced now**, not deferred to the phase with visible error UI.
    Frontends cannot render "what failed, where, why, what now" (§8.5) if the wire only
    carries strings, and retrofitting an error type across a settled API is worse.

## Risks / Trade-offs

- [Broadest API break the project has made — every consumer must move at once] → all
  consumers are in-workspace and the snapshot bumps in the same change; `helm-cli` is
  the only real client today, so the blast radius is bounded and mechanically checked.
- [Registry snapshot becomes noisy and gets rubber-stamped, defeating its purpose] →
  snapshot only ids, argument schemas, and default bindings; deliberately exclude
  titles and categories, which churn for cosmetic reasons.
- [Directory-size jobs leak threads or report against a stale listing] → cancellation
  is a requirement with its own scenario, and the harness's stepped clock plus
  `FakeVfs` deep-tree fixtures test it deterministically.
- [Workspace becomes a god object as panes, tabs, selection, registry, and keymap all
  land at once] → these are separate capabilities with separate spec files and separate
  modules; the workspace composes them and owns only the event bus and the pane/tab
  tree.
- [Per-navigation session construction makes rapid navigation expensive] → each
  navigation already implies one enumeration; the risk is thrashing on held-down keys,
  mitigated by the fact that enumeration streams and a superseded session is cancelled
  on drop. Worth watching in 2B when real key-repeat arrives.
- [Phase 2B's viability is still unproven] → R9's Linux webview spike runs in parallel
  with this change specifically so 2B does not begin on an unvalidated assumption; it
  does not block any task here.

## Migration Plan

In-workspace consumers only, sequenced so the tree stays green: `helm-platform` drive
enumeration → `helm-vfs` `MountTable` delegation → core command registry → keymap layer
→ workspace/pane/tab model → selection model → `helm-api` v2 types and snapshot →
`helm-cli` subcommands → CI registry-snapshot gate. Rollback is `git revert` of the
change; there is no external contract and no persisted state to migrate, since
persistence lands in 2B.

## Open Questions

None blocking. Two items are deliberately settled rather than open: locale-aware
collation stays deferred from Phase 1, and file operations stay unregistered until
Phase 3 so the registry snapshot does not churn when `helm-ops` lands.
