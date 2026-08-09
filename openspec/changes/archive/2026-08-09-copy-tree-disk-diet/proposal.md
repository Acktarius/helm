## Why

Full-profile `soak copy-tree` asks for ~133 GB free because preflight projects every tree that ever exists under the fixture root (3× whole forest + 3× large-subset worst case) and then applies the suite’s 2× headroom. That double-counts sequential work: the gated large-file pair finishes before the whole-forest pair, but those destinations stay on disk and in the projection. Hosts with ~100 GB free skip a gate whose §3 measurement is only ~1 GB of large-file bytes — absurd for the same test.

## What Changes

- After the gated large-file copy pair (and mechanism probe), remove the large-subset source and both large-only destinations before the informational whole-forest pair.
- Change `projected_requirement` to the **peak concurrent** footprint across those sequential phases (max of gated-phase peak and whole-forest-phase peak), not the lifetime sum of all trees.
- Keep soak-suite **2×** headroom, the **0.95** large-file ratio, 1M/100k entry counts, and the size mix unchanged (ADR-0064: do not loosen budgets onto convenience).
- Update `docs/soak.md` disk/headroom numbers to match the honest peak projection.

## Capabilities

### New Capabilities

_(none)_

### Modified Capabilities

- `soak-scenarios`: copy-tree MAY tear down completed-phase fixtures before later phases; disk/inode preflight projection SHALL be peak concurrent usage across phases.
- `soak-suite`: clarify that “projected” bytes/inodes for the disk guard are the scenario’s peak concurrent requirement (2× headroom rule unchanged).

## Impact

- Code: `apps/helm-cli/src/soak/copy_tree.rs` (projection + cleanup), tests therein; possibly module docs.
- Docs: `docs/soak.md` (full-profile disk requirement table/prose).
- Specs: `openspec/specs/soak-scenarios/`, `openspec/specs/soak-suite/`.
- No CLI flag changes; no change to release-gate budgets or profiles.

## Decision record

No ADR — non-architectural change
