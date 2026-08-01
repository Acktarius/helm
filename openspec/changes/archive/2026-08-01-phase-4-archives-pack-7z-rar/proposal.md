## Why

Slice (i) made zip/tar browsable and copyable, but Phase 4’s exit still requires **pack** (Alt+F5) and **7z/rar** read mounts. Without a pack job and those formats, archives are only half a TC workflow and `unrar` licensing (R5) stays unaddressed.

## What Changes

- Dedicated operation-engine **`Pack`** job: build a new `.zip` / `.tar` / `.tar.gz`/`.tgz` from selected sources at a destination path (extension selects format); conflict policy like copy; cancel-safe atomic publish.
- Command **`file.pack`** (`NameArgs`) + keymap **`Alt+F5`**; sources = selection or cursor; dest = other-pane cwd + name; product-loop via `helm-cli`.
- **7z** read-only archive provider + sniffer/enter (unpack = ordinary copy out).
- **Rar** read-only provider behind Cargo feature **`unrar`** (default **off**); clear refuse when feature disabled.
- Fuzz/corpus smoke for 7z list (CI default); rar coverage only with the feature (or deferred optional job).
- Docs: running-helm + MVP-PLAN slice (ii) status; tech-stack pins.

**Not in this change:** extract wizards, encrypted archives, packing as 7z/rar, write into 7z/rar mounts, move-into-pack (delete sources after).

## Capabilities

### New Capabilities

- `archive-pack`: pack job request, format-from-extension, conflict/cancel publish contract, `file.pack` / Alt+F5 wiring, CLI product-loop acceptance.

### Modified Capabilities

- `archive-provider`: add 7z (always) and rar (feature-gated) sniff + read-only providers; pack formats remain zip/tar/gz for create-new-archive.
- `operation-engine`: new `Pack` job kind with scan/progress/journal/conflict behavior (extend “jobs never blocking” list).
- `command-registry`: register `file.pack` with `NameArgs`.
- `keymap`: bind `Alt+F5` → `file.pack` on the default map.
- `workspace-session`: enter mounts 7z (and rar when feature on); rar refuse when feature off.
- `ci-reliability`: 7z fuzz corpus replay in default CI; rar stays off in default jobs.

## Impact

- **Crates:** `helm-ops` (Pack job), `helm-vfs` (7z/rar + pack encode helpers), `helm-core` (command/keymap/enter), possibly `helm-api` snapshots if job kinds are exported, apps for CLI/keymap.
- **Deps:** `sevenz-rust`; `unrar` behind feature (tech-stack).
- **Docs / ADR:** likely pack job + extension dest; `unrar` default-off (R5).

## Decision record

This change is recorded as ADR-0030 (docs/adr/0030-pack-job-format-from-destination-extension.md) and ADR-0031 (docs/adr/0031-rar-behind-default-off-unrar-feature.md). ADR-0028 notes pack/7z/rar are no longer deferred.
