## Context

`SftpProvider` (ADR-0034/0035) uses a one-shot SSH+SFTP session behind a mutex.
Chunk I/O errors become `VfsError::Io`; Engine fails the item and abandons
staging. `ReadSource`/`WriteSink` are sequential; Engine has no byte-offset
checkpoint. FixtureServer has no mid-transfer kill API. MVP-PLAN §3 and
ADR-0035 defer reconnect pool + resume-from-offset to Tier 2c.

## Goals / Non-Goals

**Goals:**
- Shared remote-connection handle with reconnect-with-backoff + re-auth for SFTP.
- Mid-transfer survival: disconnect during copy → reconnect → resume from offset
  inside SFTP read/write handles without Engine API changes.
- Fixture API to drop active client connections for deterministic tests.
- Crate + helm-cli e2e proof; `watch` stays false.

**Non-Goals:**
- Keychain / key auth beyond current password path.
- SMB provider / mDNS / TOFU UX / connection-manager UI.
- Changing `VfsProvider` to async; Engine journal mid-file checkpoints.
- Idle pane auto-reconnect after user-initiated disconnect.

## Decisions

1. **Provider-transparent resume (Approach A)** over Engine-aware pause.
   Handles track `offset: u64`. On reconnectable I/O failure: session
   reconnects with backoff, reopen remote path, seek to offset (russh-sftp
   `File` already tracks position / supports seek), continue the same chunk
   call. Exhausted backoff surfaces `Io` as today.
   *Alternatives:* Engine `Disconnected` → pause (larger API); whole-item retry
   only (misses MVP offset resume).

2. **Extract `SftpConnection` (or `RemoteSession`) handle** owned by
   `SftpProvider`: connect options, runtime, current session, reconnect policy
   (exponential backoff, capped attempts, jitter optional). Provider methods
   obtain a live `SftpSession` via the handle; after reconnect, subsequent
   opens use the new session. Shape should be reusable later for SMB (same
   policy knobs), but SMB is not implemented here.

3. **Disconnect classification** — internal helper (or typed path) mapping
   channel/TCP/session-closed / EOF-style russh errors to “reconnectable”.
   Auth failures and ordinary remote status codes (NotFound, permission) MUST
   NOT trigger reconnect.

4. **Write staging across reconnect** — reopen the existing `.helm-staging.*`
   remote file for append/seek-write (do not create a new exclusive staging).
   Finish/rename path unchanged after successful flush.

5. **Fixture disconnect** — `FixtureServer` tracks accepted sessions and
   exposes `disconnect_clients()` (close channels / drop TCP) without tearing
   down the accept loop, so the same server accepts the reconnect.

6. **Engine unchanged** unless a bug surfaces; product proof is ordinary
   `file.copy` during fixture disconnect.

7. **Backoff defaults** — small fixed schedule suitable for tests
   (e.g. ~50–200ms then doubling, max ~5 attempts); overridable in tests via
   connect options or test-only setters if needed.

## Risks / Trade-offs

- [Risk] Seek/reopen after partial write fails on some servers → Mitigation:
  fixture implements seek; conformance test; on reopen failure abandon staging
  and surface `Io`.
- [Risk] Holding stale file handle after session death → Mitigation: always
  replace handle after reconnect; never reuse old `File` across sessions.
- [Risk] Reconnect storms on persistent outage → Mitigation: capped attempts;
  then fail job as today.
- [Risk] Mutex serialization during reconnect blocks other ops → Mitigation:
  acceptable for single-session MVP; document; pool fan-out deferred.

## Migration Plan

- Additive behaviour inside `helm-vfs`; no CLI flag required for happy path.
- Update MVP-PLAN Tier 2: reconnect-with-backoff proven; keychain/SMB still deferred.
- Archive → ADR for connection-handle + transparent resume (or stamp No ADR if
  judged non-architectural — prefer ADR given ADR-0035 deferred this).

## Open Questions

None — user directed autonomous finish of Phase 5 slice 2c with recommended design.
