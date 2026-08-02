# 0031. Rar support is an opt-in unrar Cargo feature (default off)

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-vfs / distribution
- **Related**: openspec/changes/archive/2026-08-01-phase-4-archives-pack-7z-rar/, MVP-PLAN R5, openspec/specs/archive-provider/spec.md, docs/tech-stack.md

## Context

Phase 4 needs rar browse/unpack for TC parity, but `unrar` is freeware-licensed
(not FOSS). Shipping it on by default would poison default/CI and many distro
channels (MVP risk R5).

## Decision

- `helm-vfs` (and forwarded apps) expose a Cargo feature **`unrar`**, **default
  off**. Enabling it compiles the read-only `RarArchiveProvider` and allowlists
  `.rar` for sniff/Enter.
- Default builds MUST refuse `.rar` as an enterable archive with a typed error
  (no silent no-op that looks like “Enter does nothing”).
- 7z is always available (read-only) via `sevenz-rust` — not license-gated.
- CI default matrix stays without `unrar`; rar fuzz is not required on that gate.

## Alternatives considered

- **On by default** — rejected: FOSS/CI and distro packaging conflict.
- **Defer rar entirely** — rejected: R5 asked for a feature-flag seam now.
- **Shell out to system `unrar` only** — rejected as primary path; crate behind
  the feature keeps VFS testing coherent (tempfile staging accepted).

## Consequences

### Positive
- Default/CI remain FOSS-clean; license decision is per-channel.
- Provider seam proven for later packaging choices.

### Negative
- Most builds cannot open rar until operators opt in.
- `unrar` needs a filesystem path → provider may stage parent VFS bytes to a tempfile.

### Neutral
- Encrypted rar/7z remain typed refuse.

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-4-archives-pack-7z-rar/`
- Spec: `openspec/specs/archive-provider/spec.md`
- MVP-PLAN R5; `docs/running-helm.md` enable notes
