# Proposal: phase-7-docs

## Why

MVP Phase 7 still lacks end-user documentation. `running-helm.md` is the
agent/developer how-to; a TC user switching to Helm needs a practical guide and
a “your hands already know Helm” migration cheat sheet. The keymap reference
already exists as `helm-cli keymap list`.

## What Changes

- Add `docs/user-guide.md`: install/open, dual panes/tabs, selection and
  F5–F8/queue/trash, archives, find/view/quick-view/multi-rename, connections
  and OS-mounted NAS, settings/keymap pointers, honest MVP gaps.
- Add `docs/tc-migration.md`: TC→Helm chord cheat sheet plus short §7.2
  deviation callouts.
- Link both from `docs/AGENT-INDEX.md`; add a one-line user-docs pointer from
  `docs/running-helm.md`.
- Mark the MVP-PLAN Docs bullet shipped (keymap reference already headless).

## Capabilities

### New Capabilities

- `user-docs`: end-user documentation contract — required guides, sections, and
  discoverability from the agent index / running-helm pointer.

### Modified Capabilities

*(none)*

## Impact

- New markdown under `docs/`; AGENT-INDEX, running-helm pointer, MVP-PLAN status.
- No runtime/product code changes; no `helm-api` impact.
- Relies on existing packaging.md and ARCHITECTURE §7 for accuracy.

## Decision record

No ADR — non-architectural change
