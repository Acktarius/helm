## Context

The browser slice supplies typed routes and persisted remote intent; the connections slice supplies record IDs and bounded attempts. Today workspace restore falls back to a local safe root when a remote cannot open, SFTP retries inside its reusable connection handle, and the operations redesign supplies active/history/detail observation.

This slice consumes all predecessors after they complete and sync. It modifies existing restore/startup requirements explicitly, rather than pretending retained remote routes already ship. Read [proposal](proposal.md), [NETWORKING](../../../../design/workspace-refresh/NETWORKING.md) and [operations design](../2026-09-09-workspace-operations-redesign/design.md).

## Goals / Non-Goals

**Goals:** retain remote intent, keep local startup/work usable, present existing recovery honestly, and give each pane/job a useful next action.

**Non-Goals:** new retry schedules, automatic SMB write resume, new providers, permanent offline file cache, a daemon or a second operation queue.

## Decisions

### 1. Unavailable is a route state, never a local path substitution

Represent an unavailable remote with endpoint, relative path, last error, captured selection/scroll intent and at most the last bounded listing window. No ListingSession that resolves local data sits behind this route. Empty cache is a valid state; never manufacture rows. Persist the same remote File descriptor introduced by browser rather than serializing stale rows, EntryIds, secrets or an OS-temporary mount path as the sole identity.

On reconnect resolve the exact endpoint/mount, open the intended folder, refresh and rebind only valid names/identifiers before enabling file commands. Denied/missing folder is distinct from transport failure and must not trigger reconnect. Go to Home deliberately navigates to the safe local root and discards incompatible selection.

Alternative: keep safe-root fallback. Rejected for known remote intents because it loses context and makes unrelated local files appear in a remote task. Local invalid paths and corrupt session files retain existing safe fallbacks.

### 2. Local restore and remote restore have separate readiness

Build pane/tab identities and usable local routes promptly. Schedule silent opted-in remote reconnects through the existing bounded attempt coordinator; publish a live remote listing only after a matching usable mount exists. Remote tabs without credentials or successful reconnect become Unavailable. No startup prompt, automatic pane navigation or speculative local collision is allowed.

The current saved-SFTP-reconnect-before-session-restore promise is narrowed to reconnect-before-live-remote-listing, while local routes may already be usable. Modify connection-manager, workspace-session and desktop-shell requirements together. Preserve skip-if-listed, exact share identity, short silent SMB wait, Location-wins after child failure, opt-out and bounded diagnostics.

### 3. Provider owns retry; operation engine owns work outcome

Instrument the existing SFTP connection handle's bounded retries with attempt generation, stage and reason. Do not start a UI retry timer or classify not-found/permission errors as disconnect. Stop retrying cancels the relevant provider attempt and propagates its actual outcome to dependent operations; clearly show affected jobs and do not claim this is a harmless view-only action. Explicit Disconnect suppresses remount until explicit connect or a later opted-in workspace startup.

A mounted SMB failure exposes explicit reconnect through its OS adapter. Never copy SFTP's offset-resume guarantees onto SMB. Job observation adds Waiting for connection only while the engine is genuinely blocked on a recoverable provider attempt. Failed/exhausted work remains Needs attention/Review; bytes/rate/ETA do not progress during wait. Existing SFTP transfer resume preserves its byte-exact contract.

### 4. Share state without sharing presentation ownership

Core/API expose bounded endpoint recovery and affected job/tab IDs plus typed available actions. The operations detail view consumes job observation; a pane consumes route observation. Startup has one dismissible count/summary, per-record reasons and explicit Sign in/Retry. Dismissing the summary is session-only and does not erase reasons.

Desktop shell retains ownership of resolved configuration paths and bridge diagnostics; core owns remote attempt/restore decisions. Bridge forwards the bounded report without a second failure-state engine. CLI and TUI expose the same domain decisions with platform-appropriate presentation.

## Risks / Trade-offs

- A late mount replaces a newly chosen local tab → enforce subscriber/tab/route generation guards inherited from connections.
- Stale rows look live → label last-loaded time, disable unsafe actions in core, retain readable text and mark capacity unavailable.
- Session contains legacy mount paths without endpoint identity → use only trustworthy migration evidence; preserve an unresolved remote intent when known remote, never guess another share or use a local collision.
- Stop retrying affects several consumers → expose affected job/tab references, scope the action by attempt ID and test shared-provider cancellation.
- Recovery hides failed work → operation outcome/history remains authoritative and issue acknowledgement never erases it.

## Migration Plan

Consume the new route/session schema and saved IDs from predecessors; no additional on-disk version is required merely for an in-memory Unavailable state. Capture its intended remote File descriptor for the next restart. Upgrade v1 through browser's migration and leave existing bad-local-path/corrupt-store fallback unchanged. New remote descriptors must be read before trying their former mount paths.

Rollback to the browser/connections implementation restores its older safe-root behavior but preserves the same persisted intent; rollback to pre-route binaries requires the documented session backup. Keep the old journal format/readability and do not journal speculative resumes. An ADR must explicitly amend ADR-0091's startup ordering and recorded remote fallback when this change is implemented.

## Open Questions

No automatic SMB resume support is assumed. If provider instrumentation cannot expose Waiting truthfully, implement the missing bounded observation as required scope; a frontend fake or silent omission of N13 is not acceptable. Any new native harness infrastructure is a separately identified project under AGENTS.md.

## Verification

Use a held fake remote and stepped clock to prove local commands complete without releasing remote work, retries have one owner and bounded count, Stop has a final result, and startup has no auth prompts. Actual CLI processes must flush/reopen remote intent, refuse local collisions, reconnect exact shares and prove byte-exact SFTP copy through an injected disconnect. Native captures cover N13–N14 and startup/sign-in, deliberate-disconnect, denied-folder and exhausted-job variants, then the complete N01–N22 workflow. Record OS runtime limits and actual e2e outcomes; no soak tests unless requested.
