# 0164. Managed folders use an open, location-bound lease

- **Status**: Accepted
- **Date**: 2026-12-03
- **Area**: Core, configuration and file formats
- **Related**: [archived change](../../openspec/changes/archive/2026-12-03-managed-folders-report/proposal.md), [managed folders plan](../managed-folders-plan.md)

## Context

Temporary, scratch and evidence folders made by people, test runners and coding agents have no record of why they exist or how long to keep them, so they are never cleaned up. Helm needs to manage such folders on any OS and toolchain, and tools that never link Helm must be able to describe the folders they create. Later changes will move and delete folders based on this information, so it must fail safe.

## Decision

Helm manages only direct children of roots the user enrolls in `managed.toml`; paths live in machine-local `managed.local.toml`, and a root without a local path is dormant. Built-in defaults enroll nothing. Overlapping roots, volume roots and paths reached through links are rejected.

Each managed folder may carry `.helm-lease.json`, an open JSON format (`schema: helm.lease/v1`, JSON Schema in `docs/schemas/`) that any tool can write. Helm reads it without following links, bounds it to 16 KiB, rejects duplicate keys and newer versions, and preserves unknown fields byte for byte on rewrite. A lease with a `path` counts only when that path is the folder's own canonical path, so a copied folder carries no authority; a lease without `path` is reported as unbound. Retention is clamped between the type's default and the policy limit. Helm never assigns retention to a folder without a lease; `adopt` is the explicit way to add one, and `--replace` the explicit way to replace an unreadable one.

Configuration is changed through `helm-cli managed config` with `--json` and `--dry-run`, validated by the same loader, and described by one record per setting that every frontend and agent reads.

## Alternatives considered

NTFS alternate data streams or extended attributes hide the metadata from search tools, archives and people, and do not exist everywhere. A central database of folders loses track when folders are copied or moved by other tools and cannot be written by tools without Helm. Backfilling expiry onto existing folders would assign a deletion decision to work whose owner is unknown.

## Consequences

Positive: any tool or agent can label folders without Helm installed; reports explain every folder; later cleanup can rely on location binding, pins and clamped retention. Negative: an unbound lease cannot prove it was not copied, so cleanup must treat it as not eligible for automatic action; `chrono` becomes a direct `helm-core` dependency for RFC 3339 timestamps. Neutral: the lease format is now a public contract that changes only through a new schema version.

## References

[managed-folders spec](../../openspec/specs/managed-folders/spec.md), [folder-lease spec](../../openspec/specs/folder-lease/spec.md), [lease schema](../schemas/helm-lease-v1.schema.json).
