# 0137. Portable favorites use a separate public schema

- **Status**: Accepted
- **Date**: 2026-11-16
- **Area**: Favorites interchange and public data contracts
- **Related**: [F9 archive](../../openspec/changes/archive/2026-11-16-favorites-import-export/proposal.md), [ADR-0136](0136-favorite-imports-accept-bounded-navigation-data.md), [ADR-0119](0119-favorites-use-stable-typed-identity-and-serialized-v2-transactions.md), [ADR-0126](0126-favorites-store-writes-the-lowest-schema-version-its-contents-need.md)

## Context

The private hotlist contains local identities and saved-connection references.
Its content-derived versions describe storage capabilities; the frontend API
describes commands and observations. Copying either as an interchange format
would couple portability to machine identity and unrelated version changes.
GTK bookmarks cannot represent richer favorites.

## Decision

Define a separate public version1 TOML schema for portable favorites. Preserve
supported navigation intent, labels, groups, order, aliases, quick keys, views,
pairs and dynamic templates. Export non-secret remote descriptors rather than
private connection identities. Exclude favorite/group IDs, store revisions and
credentials. Import creates fresh identities and matches existing saved
connections under ADR-0136. Keep this version independent of private hotlist versions
and the frontend API version; parse it strictly with bounded input and typed
unsupported entries rather than copying private models.

Offer GTK bookmarks as an explicitly lossy secondary format with dropped-field
counts. Publish either format only to an explicit destination, with overwrite
confirmation and protection for the live store and related files. Recents and
learned folder suggestions are outside this export contract.

## Alternatives considered

- **Copy private hotlist TOML**: rejected because identities are machine-local
  and private storage evolves independently.
- **Serialize API enums directly**: rejected because transport observations and
  command evolution are not a document compatibility policy.
- **GTK-only export**: rejected because richer favorite intent cannot round-trip.

## Consequences

### Positive

- Moving favorites carries no private record identity or credentials.
- Richer navigation intent round-trips into fresh stores.
- Private storage and API versions can evolve independently.

### Negative

- The public schema has its own compatibility and validation obligations.
- Exports still contain paths, hosts and template references to review before
  sharing; excluding secrets does not remove all private data.

### Neutral

- Foreign formats remain intentionally lossy; the specification and checked
  example own exact public field definitions.

## References

- [Archived design](../../openspec/changes/archive/2026-11-16-favorites-import-export/design.md)
- [Interchange contract](../../openspec/specs/favorites-interchange/spec.md)
- [Checked portable example](../../crates/helm-core/favorites-export.toml.example)
- [Executed round trips](../../design/workspace-refresh/evidence/favorites-import-export/doc-examples/README.md)
