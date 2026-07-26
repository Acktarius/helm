## Why

Phase 1 delivered a fast listing engine but nothing that models *using* a file
manager: `helm-core` has no panes, tabs, cursor, selection, navigation history,
command registry, or keymaps, and `Command::Navigate` is still a typed
`Unsupported` error. Under **P2** all of that is product logic that belongs in core
and is provable through `helm-cli` without pixels, so building it headless first
makes the Phase-2B desktop shell a genuinely thin renderer — and makes any
non-thinness a core defect caught before the shell calcifies around one frontend.

## What Changes

- New **workspace model** in `helm-core`: two pane columns, each owning its own tab
  strip; per-tab cursor, directory history, sort, and filter; active side and active
  tab. Navigation (`Navigate`, parent, root, enter directory, refresh, swap panes,
  open-in-other-pane) replaces a tab's `ListingSession` rather than re-pointing it,
  preserving the Phase-1 property that sessions are immutable in their path.
- New **selection model** with exact Total Commander semantics (`Insert` toggles and
  advances, `Space` toggles and computes directory size, `Num +`/`−`/`*` pattern
  select/deselect/invert, `Ctrl+A`), keyed on the stable `EntryId`s ADR-0007
  introduced, so selection survives sort and filter changes.
- New **command registry**: named command IDs (`nav.parent`, `panel.switch`, …) with
  human titles, typed+schema'd argument payloads, and default bindings; plus registry
  enumeration and fuzzy matching that back the command palette.
- New **keymap layer**: TOML keymap data mapping chords (including prefix chords) to
  command IDs, with **variant layers** shipping now so `helm-tui`'s terminal-safe
  alternates are a data file at Phase 3½, not a code change. The Total Commander
  default map is snapshot-guarded, which makes the **P3 compatibility contract
  mechanically enforced** for the first time.
- New **drive/mount enumeration** in `helm-platform`, behind portable traits and
  cached — fixing the current defect where `MountTable::platform_local()` re-probes
  `A:`–`Z:` with `Path::exists()` on **every call** on Windows.
- **BREAKING** `helm-api` rework: addressing moves from path strings to opaque
  `PaneId`/`TabId` (closing the ambiguity `dispatch.rs` documents as Phase 2's job);
  new `Execute { id, args }` command; new `Workspace` and `Commands` queries; new
  serde `ApiError` carrying what failed, where, why, and what now; `Row` gains
  `selected`; `WindowResult` gains `cursor_index`; events gain a pane/tab tag.
  Schema snapshot bumps in this change per the regression contract.
- **Event fan-out**: the workspace owns one event bus and republishes tagged per-tab
  events, since `ListingSession::events()` is single-subscriber by construction.
- `helm-cli` grows subcommands that drive panes, tabs, navigation, selection, and
  keymap resolution headless — the P2 definition of done for every item above.

Deliberately **not** in this change: Tauri, SolidJS, theming, virtualized rendering,
Playwright, palette *presentation*, session persistence across restart (needs 2B's
config format), and file operations F5–F8 (Phase 3).

## Capabilities

### New Capabilities

- `workspace-session`: pane columns, tab strips, active side/tab, per-tab cursor and
  directory history, navigation commands, tab lifecycle, hotlist, and the workspace
  event bus.
- `selection-model`: Total Commander selection semantics over stable `EntryId`s,
  including pattern select/deselect/invert and cancellable directory-size computation.
- `command-registry`: named commands with typed argument schemas, dispatch, and
  registry enumeration plus fuzzy matching for palette backing.
- `keymap`: keymap data format, chord and prefix-chord resolution, variant layers, the
  TC default map, and its snapshot guard.
- `platform-drives`: cached drive/mount enumeration behind portable `helm-platform`
  traits.

### Modified Capabilities

- `frontend-api`: pane/tab addressing replaces path addressing (**BREAKING**);
  `Execute` command; `Workspace` and `Commands` queries; `ApiError` on the wire;
  `Row.selected`; `WindowResult.cursor_index`; pane/tab-tagged events.
- `listing-engine`: rows produced by the table carry selection-neutral defaults; the
  session layer is authoritative for cursor and selection state.
- `vfs-provider`: `MountTable` resolves its mount set from `helm-platform` drive
  enumeration rather than probing per call.
- `helm-cli-ls`: new subcommands exercising panes, tabs, navigation, selection, and
  keymap resolution headless.
- `ci-reliability`: the command-registry snapshot (IDs, argument schemas, default
  bindings) becomes a CI gate enforcing the P3 keymap contract.

## Impact

- Crates: `helm-core` (largest change — new workspace/selection/registry/keymap
  modules), `helm-api` (breaking rework + snapshot), `helm-platform` (first real
  code; currently 17 lines), `helm-vfs` (`MountTable` delegates enumeration),
  `apps/helm-cli` (new subcommands), `helm-testkit` (fixtures for keymaps and
  multi-pane scenarios).
- All API consumers are in-workspace, so the breaking change is contained and the
  schema snapshot updates in this change per the regression contract.
- CI: new registry snapshot gate; `helm-platform` coverage floor (≥ 80%) now applies
  to real code rather than a single error variant.
- No new runtime dependencies expected beyond a TOML keymap loader (`toml`, already
  used by `helm-testkit`) and a fuzzy matcher for the palette.
- Every API addition is reviewed against risk **R8** ("could this call cross a
  socket?") so the post-MVP remote-core topology stays open (ADR-0004).

## Decision record

This change is recorded as ADR-0009 (docs/adr/0009-string-command-ids-with-snapshotted-registry.md),
ADR-0010 (docs/adr/0010-tab-addressed-transport-neutral-api.md), and
ADR-0011 (docs/adr/0011-entryid-stability-scoped-to-one-enumeration.md).
