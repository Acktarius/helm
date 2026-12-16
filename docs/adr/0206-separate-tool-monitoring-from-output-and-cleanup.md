# 0206. Separate tool monitoring from output routing and cleanup

- **Status** Accepted
- **Date** 2026-12-17
- **Area** Developer Storage, worker scheduling and all three clients
- **Related** ADR-0185, ADR-0205 and the [OpenSpec change](../../openspec/changes/archive/2026-12-17-simplify-developer-storage/)

## Context

Developers want one place for new build and test output. Many tools already use a cache or a project-specific directory. Installing a tool can introduce new files without the developer having approved a redirect or deletion. The Advanced editor mixed these choices with retention and session setup. A slow inventory could also hide a recent free-space measurement.

## Decision

Let the core monitor detected tools in approved folders by default and remember explicit exclusions. Require separate, reviewed authority for future output paths and automatic deletion. Retire the Advanced setup flow and expose existing integrations through targeted review and restore. Publish drive readings before bounded inventory work. Use inventory to locate candidates and revalidate each removal under the current policy.

## Alternatives considered

- Restoring shell hooks and global temp redirects would affect unrelated programs and miss tools that set their own paths.
- Automatically routing every newly detected tool could replace a custom cache setting or force a second download.
- Waiting for a complete inventory before reporting space would turn a busy or unavailable folder into stale drive health.

## Consequences

### Positive

Setup works with no installed tools or destination. A supported child process can receive an isolated output directory without changing the environment of other applications. A simultaneous check can report activity while a scan continues.

### Negative

Tools outside a supervised launch may still write elsewhere. Existing data remains at its old path, and a reviewed change can leave two caches to inspect. Inventory can lag behind drive readings.

### Neutral

Legacy configurations and explicit CLI commands remain available. A previous client must refuse settings that it cannot safely interpret. The user can restore an owned setting independently of monitoring.

## References

- [Developer Storage](../../openspec/specs/developer-storage/spec.md)
- [Tool wiring](../../openspec/specs/managed-tool-wiring/spec.md)
- [In-place protection](0205-protect-developer-storage-in-place.md)
