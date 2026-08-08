# Proposal: f75-local-copy-fast-path

## Why

The soak release gate's copy-tree scenario measures engine large-file copy at ~20%
of native `cp` (finding F75) against ARCHITECTURE §3's ≥95% budget — the first time
that budget was ever measured. The cause is the userspace chunk loop; native tools
use in-kernel copy (`copy_file_range`/reflink). MVP-PLAN Phase 3 deferred
"provider-negotiated fast paths" as optimisations; the gate has made the deferral
due: the MVP release is mechanically blocked (ADR-0063/0064) until the large-file
gate goes green.

## What Changes

- `VfsProvider` gains an **optional same-provider fast-copy operation** (default
  unsupported), advertised through `Capabilities` (capability-honest through the
  mounted facade).
- `LocalProvider` implements it with platform mechanisms — Linux `copy_file_range`
  (reflink attempt first on same-fs), macOS `clonefile`/`copyfile`, Windows
  `CopyFileExW` — in **bounded segments** with an engine `Control` check per
  segment, writing into the **same staged temp** the streaming write path uses so
  atomic publish and never-observable-incomplete semantics hold unchanged.
- `helm_ops::Engine` negotiates per item: same provider + capability → fast path;
  otherwise (cross-provider, archive, SFTP, FakeVfs) the existing chunk loop. Any
  fast-path failure (EXDEV, unsupported, runtime error) falls back to the chunk
  loop for that item, once, silently.
- `helm-testkit` keeps FakeVfs generic-only (fault-injection coverage untouched)
  and gains a path-taken observation knob so negotiation and fallback are
  testable.
- Acceptance: `soak copy-tree --profile smoke --check` large-file gate goes green
  (≥0.95) on the calibration host; finding F75 resolved; the whole-forest
  informational ratio (F74) stays ungated.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `vfs-provider`: optional fast-copy in the provider method set, capability-
  advertised and path-honest through mounts.
- `vfs-write`: fast copy obeys the staged/atomic write contract (never-observable-
  incomplete; conformance suite covers it where supported).
- `local-provider`: implements the fast copy with platform mechanisms and atomic
  publish.
- `operation-engine`: copy items negotiate the fast path per item with silent
  single fallback; pause/cancel bounded delay and per-job progress hold on the
  fast path.

## Impact

- `crates/helm-vfs` (provider trait, Capabilities, LocalProvider, mounted facade),
  `crates/helm-ops` (engine copy item path), `crates/helm-testkit` (path-taken
  knob), conformance suite.
- `helm-cli`/frontends: no interface changes; copy jobs get faster.
- `docs/soak.md` calibration update; findings F75 resolved; docs/ARCHITECTURE §3
  copy budget finally measurable green.

## Decision record

ADR-0065 — Local same-provider fast copy via kernel mechanisms
(`docs/adr/0065-local-same-provider-fast-copy.md`).
