# 0124. Favorite destinations confirm recorded sources

- **Status**: Accepted
- **Date**: 2026-10-28
- **Area**: Core, frontend API and native file handoffs
- **Related**: [ADR-0096](0096-desktop-file-tools-keep-enrichment-off-listing.md), [ADR-0120](0120-core-owns-bounded-folder-navigation-and-captured-intents.md), [ADR-0123](0123-core-owns-confirmed-transfer-intents.md)

## Context

A saved folder can be chosen through a field, a picker or a spring-open drag
menu. The invoking pane, marked files, favorite and remote mount can change
before confirmation. A native drag also finishes before a person accepts the
transfer request. Treating delivery as completed movement would give the source
application permission to delete files before Helm has transferred them.

## Decision

Route favorite destinations through the core-owned confirmed transfer intent.
A field choice fills exact lossless directory text without submitting. Picker
actions capture the invoking pane's chosen files at action time; drops retain
the authenticated exported or validated external paths through native cleanup.
Bound recorded handoffs to 16,384 entries and 8 MiB of UTF-8 paths. Refuse stale or
oversized sources explicitly rather than silently choosing another set.

Finish an accepted native drop as a non-deleting Copy handshake. A retained
internal Helm Shift-drop may propose Move; an external drop always proposes
Copy. Only later explicit confirmation may enqueue the existing operation job.
Cancellation releases the request without a job or file change. This extends
ADR-0096's separation between native acknowledgement and actual transfer.

Resolve favorite IDs and current cached mount identity at action time, then
validate freshly again at confirmation under ADR-0123. Bounded search and
Hotlist-page availability are advisory observations, with no provider I/O or
implicit connection. Preparing a private page during the nominal 600 ms dwell
does not grant write authority or promise freshness when it becomes visible.

Amend ADR-0123's direct-drop scope: drops addressed to targets visible in a pane
keep their direct behavior; saved-destination routes always open confirmation.
Preserve raw literal destination text and the existing absolute-path grammar.
Do not reinterpret it as a favorite alias or replace it with a suggestion.

## Alternatives considered

- **Import immediately into the favorite** bypasses editable confirmation and
  conflates native delivery with a completed transfer.
- **Reread the active selection after drag cleanup** can transfer a different
  pane or file set from the one the user offered.
- **Authorize from hover availability** misses favorite edits and remote
  reconnections; cache observations may guide feedback only.
- **Let each frontend own transfers** duplicates rules and breaks the shared
  headless contract; all frontends use the existing core intent and queue.

## Consequences

### Positive

CLI, desktop and TUI share source identity, refusal, confirmation, conflict and
undo behavior. Native cancellation cannot authorize source deletion. Bounded
cached observations keep menus independent of provider or network latency.

### Negative

Favorite drops require a confirmation step. Large handoffs can be refused, and
an advisory available row can become unavailable before the action is accepted.

### Neutral

No persisted favorite schema, setting, queue job kind or dependency is added.
The additive destination-capable API requires matching new core/frontends;
older requests retain their documented defaults. Platform interoperability and
appearance acceptance remain separate from headless correctness.

## References

- [Archived change and evidence](../../openspec/changes/archive/2026-10-28-favorites-as-destinations/proposal.md)
- [Transfer request contract](../../openspec/specs/transfer-request/spec.md)
- [File interchange contract](../../openspec/specs/file-interchange/spec.md)
- [Folder navigation contract](../../openspec/specs/folder-navigation/spec.md)
- [Native, headless and terminal evidence](../../design/workspace-refresh/evidence/favorites-as-destinations/README.md)
