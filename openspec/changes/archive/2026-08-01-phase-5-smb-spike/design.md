## Context

MVP-PLAN R1 requires a recorded SMB viability decision before Phase 5 claims
NAS browsing. Tier 1 already ships OS network mounts as Locations
(`LocationKind::Network` → LocalProvider). Tier 2 ships in-app SFTP. Tier 3
was spike-gated among pure-Rust SMB, libsmbclient, and assisted mount.

Spike (`spikes/smb-viability/`): `smb2` is only ~102 days old with 0.x churn;
`smb` compiles but remains 0.x with known sequential-I/O limits; `pavao`
binds libsmbclient (GPL risk). No clearly production-ready in-app pick for
the default Helm binary.

## Goals / Non-Goals

**Goals**

- ADR-0038: assisted OS mount is the MVP Tier 3 NAS path.
- Specs + docs so operators know how to mount SMB/NFS and open it in Helm.
- Thin CLI verify (`drives --kind network`) + fixture product-loop script.
- Update MVP-PLAN Tier 3 status (assisted mount; in-app SMB deferred).

**Non-Goals**

- Implementing `SmbProvider` or any SMB wire protocol client.
- Linking libsmbclient / GPL into default builds.
- mDNS discovery, connection-manager UI, SMB-specific keychain.
- Changing SFTP / Remote Location behavior.

## Decisions

1. **Assisted OS mount for MVP Tier 3** — browse NAS via OS mounts already
   classified Network; Helm does not mount shares itself in this slice.
2. **No GPL in default build** — reject libsmbclient/`pavao` for product.
3. **Defer in-app SMB** — revisit under a separate `phase-5-smb-provider`
   change when a pure-Rust client is clearly viable (stable minors + real
   browse/read spike against Samba + consumer NAS).
4. **CLI filter, not a new Location command** — `helm-cli drives --kind
   network` filters platform enumeration; workspace `query locations` remains
   the product list/open path. Exit non-zero when `--require-network` is set
   and no network entries exist (operator verify).
5. **CI stays fixture-backed** — real NAS mounts are OS/host-dependent;
   product loop uses `--drives-fixture` network kind (already proven) plus a
   change script documenting the assisted-mount recipe.

## Risks / Trade-offs

| Risk | Mitigation |
| ---- | ---------- |
| Users expect “connect to NAS” like SFTP | Docs contrast: OS mounts the share; Helm opens Network Locations. |
| Dead/hung mounts | Already covered by listing deadlines (ADR-0033). |
| Pure-Rust crates mature soon | ADR revisit trigger; no sunk SmbProvider code to delete. |
| Windows UNC / mapped drive quirks | Document known canonicalize limitation already noted in helm-cli. |

## Migration Plan

None — behavior additive (CLI flag + docs). Existing Locations path unchanged.

## Open Questions

None — user waived interactive approvals; spike evidence is sufficient for ADR.
