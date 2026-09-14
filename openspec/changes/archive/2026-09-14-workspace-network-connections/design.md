## Context

Browser routes and catalogue identity come from the completed workspace-network-browser slice. Existing AddNetworkLocationOverlay and ConnectionsOverlay split setup/management, nicknames are persistence keys, and many operations report only final results. Core already owns exact SMB matching, SFTP host trust, keychain access and busy-disconnect safety.

Read [proposal](proposal.md), [NETWORKING](../../../design/workspace-refresh/NETWORKING.md) and [browser design](../archive/2026-09-13-workspace-network-browser/design.md). Depend on the browser completing/syncing; do not implement overlapping workspace changes in parallel.

## Goals / Non-Goals

**Goals:** a single editor, stable saved identity, observable attempts, truthful distinct outcomes, safe late completion, explicit sign-in/trust and practical saved management.

**Non-Goals:** unavailable remote restore, new retry policy, new authentication methods or protocols, native SMB and forced unmount.

## Decisions

### 1. Separate record, endpoint, mount and attempt IDs

This saved record ID is a distinct namespace from the browser slice's
`CatalogueRow.id` (`ep:smb:{host}/{share}`, `ep:sftp:{user}@{host}:{port}`),
which is a canonical-endpoint identity computed from host/share/account, not
from any saved record. Migrating legacy nickname-keyed records to stable IDs
MUST NOT change an endpoint's `CatalogueRow.id`; a saved record only carries
an optional pointer to the endpoint it names.

Introduce stable opaque saved record IDs with editable unique display names; deliberate aliases may point to the same endpoint under different names. Rename updates that ID atomically and does not rewrite credential accounts or mount identity. Legacy nickname save/upsert and connect/delete routes remain compatibility entry points resolved by unique name; the new editor uses explicit create/update-by-ID and treats collisions as errors, not implicit overwrite.

Use existing identity generation facilities without adding a dependency. On migration allocate once and persist atomically; an interrupted migration leaves legacy data intact. Credentials stay keyed by the existing protocol/account identity, outside TOML.

Alternative: keep names as identity. Rejected because rename and late updates can target a different connection. Endpoint-only identity was rejected because deliberate aliases and preferences are distinct from the mounted endpoint.

### 2. One bounded attempt coordinator in core

Capture action, endpoint, subscriber identity and navigation intent under the workspace lock; run OS/provider work outside it; reconcile short updates under lock. Stages distinguish validating, verifying host, credentials required, authenticating, waiting for OS, locating mount, opening and finished. Wire values are typed, not parsed log text.

Reuse compatible work for the same exact endpoint/account/auth context/action. Each subscriber has its own pane/tab/route generation and optional save intent; sharing transport does not share credential-consent or saved-record updates. Closing one prompt detaches only that subscriber. Serialize incompatible connect/disconnect for an endpoint; mount ambiguity requires explicit mount selection.

Bound pending admission (32 workspace attempts), terminal retention (128 results), per-attempt subscribers (32), and query windows (default 64/max 128). Coalesce repeats or return Busy instead of allocating indefinitely; never evict in-flight attempts. Keep platform deadlines: share browse default 15 seconds, interactive SMB at most five minutes, silent SMB approximately two seconds. SFTP explicit connection timeout uses existing provider bounds; waiting for human input holds no worker/network lock and is cancelled when its last subscriber leaves. These caps are implementation requirements to test, not performance measurements.

Alternative: frontend Promise chains and one global busy flag. Rejected because they freeze unrelated work and cannot coordinate multiple panes or callers.

### 3. Cancellation is not a claim that an OS mount stopped

Cancel aborts cancellable workers. Stop waiting invalidates the caller's navigation interest and explains that OS sign-in may remain open; a late mount can enter the catalogue but must not hijack a moved/closed tab. Successful connection without valid target intent offers an explicit Open action. Legacy synchronous commands await the same coordinator within current bounds, preserving CLI compatibility rather than exposing a second lifecycle.

The success tuple records connection, navigation, shortcut persistence and optional keychain persistence separately. Save failure offers Retry save / Continue without saving; folder denied offers Choose folder / Retry listing without reauthenticating. Save only creates no attempt/network activity and remains in the editor with Saved. Not connected.

### 4. Reuse one typed editor and one active prompt step

Address comes first; explicit scheme determines SMB/SFTP and bare hosts require explicit choice. Preserve per-protocol non-secret drafts. Display SFTP Port/Start folder directly; remove empty Advanced. Reject password-bearing URLs, invalid ports/escapes and ambiguous shares before dispatch. SMB share browsing uses the previous slice, credentials remain OS-owned, and setup captures the intended pane visibly.

SFTP verifies unknown host identity before using credentials, displays actual full algorithm/fingerprint and allows explicit Trust and connect. Changed identity has no override. Missing/rejected credentials expose an unchecked Remember password choice, store only after successful auth and clear drafts on cancellation/close. Actual host verification failure is handled as typed state before any retry.

Saved locations uses list/detail, explicit Save changes/Cancel, dirty-edit protection, safe rename and confirmed Forget. Forget keeps files, mounts and credentials; Disconnect identifies the exact mount, reports affected tabs and rejects active jobs with links to existing queue. Busy/error feedback remains adjacent to the action. N06–N12/N15–N16/N18/N20–N21 belong here, with N19 integration.

## Risks / Trade-offs

- Legacy nickname APIs have upsert semantics → retain them explicitly; new editor never uses them for accidental rename-overwrite.
- Mount remains after Stop waiting → reconcile catalogue truth and suppress cancelled navigation, rather than reporting a false cancellation.
- Shared attempt crosses accounts/consent → coalesce only matching auth context; subscriber saving and secret-storage consent stay separate.
- OS helpers differ → query platform capabilities and expose truthful unsupported/denied outcomes.
- Modal and keyboard regressions → one overlay coordinator/focus trap, live gateway routing, stable row-ID focus and native acceptance.

## Migration Plan

Add a versioned saved schema with IDs, migrate legacy records without changing endpoints/startup preferences, write atomically and retain a pre-migration backup. Reject malformed/unknown schema and duplicate IDs before mutation. On rollback restore that backup only with documented loss of post-migration edits; do not silently downgrade. Update connections.example.toml and schema documentation beside the loader.

Keep session format from browser; references use endpoint identity or the new stable ID when safe. Add API variants and update exhaustive consumers/schema snapshots together; document any unavoidable wire compatibility break with an explicit version narrative. Remove superseded setup controllers only after every command/menu/autorun consumer uses the shared editor. Archive with ADR judgment for record identity and attempt ownership.

## Open Questions

No additional protocol/authentication choice is needed. Inspect provider cancellation and OS helper observability before implementation; where true cancellation is impossible, the specified abandon-observation behavior is mandatory. Missing native test infrastructure must be surfaced per AGENTS.md.

## Verification

Fixtures prove migration/restart/rename, exact mount and credentials, per-subscriber intent, stale completion, store/keychain failure after successful connection, unknown/changed keys and busy refusal. CLI must assert mount state, destination marker, record contents and unchanged sibling pane; no string-only success tests. Native evidence covers this slice's state IDs in the existing instrumented harness, at both desktop sizes and all semantic themes. No runtime e2e has run during planning.
