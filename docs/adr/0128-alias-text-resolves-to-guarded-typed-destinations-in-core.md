# 0128. Alias text resolves to guarded typed destinations in core

- **Status**: Accepted
- **Date**: 2026-11-02
- **Area**: core folder navigation / favorites / frontend contracts / CLI
- **Related**: [Alias paths archive](../../openspec/changes/archive/2026-11-02-favorite-alias-paths/), [ADR-0119](0119-favorites-use-stable-typed-identity-and-serialized-v2-transactions.md), [ADR-0120](0120-core-owns-bounded-folder-navigation-and-captured-intents.md), [ADR-0124](0124-favorite-destinations-confirm-recorded-sources.md), [ADR-0126](0126-favorites-store-writes-the-lowest-schema-version-its-contents-need.md), [ADR-0127](0127-place-activations-are-captured-two-phase-and-undoable.md)

## Context

Favorites already have stable identity and a shared folder picker. Adding
`@alias/sub/path` across the picker, Find, transfer forms and CLI could otherwise
create several parsers, trigger hidden connections while typing, or turn a
display string into a different native path. A favorite may also change between
preview and execution. ADR-0120's captured navigation and ADR-0124's recorded
transfer sources need the destination to retain the identity the user saw.

## Decision

Resolve leading-`@` folder text in core into typed destinations through the
favorites cache. Use the existing alias comparison key, require an exact alias
at commit, and keep prefix matches as bounded suggestions. Interpret the rest
literally, with platform separators and lexical parent traversal bounded by the
favorite's base. Keep directory intent and native path segments separate from
display text. Non-leading `@` and explicitly escaped literal paths retain their
ordinary meaning. Apply this syntax only to documented folder-entry and CLI
content-path arguments; names, typed paths and configuration paths stay literal.

Keep lookup and alias-name completion cache-only. Refresh rebuilds the alias
index; ordinary typing does not read the store, probe providers or connect.
Local child completion uses the existing bounded asynchronous folder mechanism
and retains typed child provenance. Remote aliases retain saved-connection
identity and append their relative rest; they do not enumerate remote children.
Navigation may connect only through the existing explicit activation workflow.
Find and transfer require an already usable remote destination and never connect
as a side effect of resolution or confirmation.

Carry the displayed alias expectation through navigation, Find and transfer
admission. Compare the current destination and intent with that expectation;
an unrelated store revision alone does not invalidate it. A changed destination
or new error returns a typed stale outcome without navigating or submitting a
job. Redisplay the current typed child and its current tab matches, discard the
old selection, and require another deliberate action. Neither a lossy display
path nor an old completion/tab observation may reconstruct the retry target.

Keep one-shot CLI expansion lazy and read-only: use one immutable, bounded
v2/v3 store snapshot only when an eligible argument begins with `@`, following
explicit store flag, `HELM_HOTLIST_FILE`, then default precedence. Refuse v1
with migration guidance and remote destinations with workspace guidance. This
changes the meaning of leading-`@` relative CLI arguments; document `./@name`,
PowerShell quoting and the absence of response-file expansion.

Validate newly assigned aliases as addressable tokens of 1–64 UTF-8 bytes,
without separators, whitespace/control characters, leading `@`, `.` or `..`.
Load legacy non-addressable aliases unchanged, retain searchability and flag
their limitation. Refuse alias expressions as favorite targets and persist
concrete typed destinations in histories and jobs. Retain ADR-0126's store
schema policy and the existing API v2 compatibility narrative with matching
updated consumers and deliberate schema snapshots.

## Alternatives considered

- **Parse and index in each frontend** — rejected because grammar, native
  identity and error behavior would diverge and the CLI could not prove the UI.
- **Resolve display paths again or retry changed aliases automatically** —
  rejected because native names can share a display and a changed target needs
  a fresh user decision.
- **Probe or connect during preview** — rejected because typing must remain
  passive and remote activation already owns connection policy.
- **Add a CLI-only alias flag or eagerly migrate its store** — rejected because
  the same syntax should work across entry points without ordinary commands
  gaining persistence side effects.
- **Reject legacy aliases during load** — rejected because an addressing rule
  must not make an otherwise usable favorites collection disappear.

## Consequences

### Positive

- All existing frontends share one grammar, bounded observations and errors.
- Stale confirmations preserve source selection and cannot redirect a job.
- CLI and native acceptance can assert actual listings, jobs and destination bytes.

### Negative

- CLI scripts using literal leading-`@` relative paths need an explicit escape.
- Consumers must retain typed expectations, completion generations and current
  tab observations rather than keeping only the displayed text.

### Neutral

- No new store schema, dependency, command ID, connection workflow or timing gate.
- Physical input coverage remains platform-specific; terminal-reported key
  events and packaged ASCII PTY checks do not certify every keyboard protocol.

## References

- [Archived design, deltas and completed tasks](../../openspec/changes/archive/2026-11-02-favorite-alias-paths/)
- [Folder navigation contract](../../openspec/specs/folder-navigation/spec.md)
- [CLI contract](../../openspec/specs/helm-cli-ls/spec.md)
- [Acceptance records and platform limits](../../design/workspace-refresh/evidence/favorite-alias-paths/README.md)
