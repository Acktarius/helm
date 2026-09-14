# Inventory — workspace-network-recovery (task 1.2)

Checked 2026-09-14 against the working tree. Line references are to the files as
read during this task.

## SFTP retry ownership

`crates/helm-vfs/src/sftp_conn.rs` owns the shared SFTP connection handle
(`SftpConnection`), used by `SftpProvider` (`crates/helm-vfs/src/sftp.rs`) and by
the mid-transfer read/write sinks.

- **Backoff schedule shape** (`SftpReconnectPolicy`, sftp_conn.rs:59-78):
  exponential — `initial_delay` (default 50 ms) before the *second* attempt (the
  first attempt after a drop is immediate), doubling per attempt, capped at
  `max_delay` (default 800 ms), for at most `max_attempts` total connect attempts
  (default 5, clamped to ≥1; see `reconnect_with_backoff_async`, sftp_conn.rs:239-270).
  Exhaustion surfaces the last connect failure as a typed `VfsError`
  (`Other`/`Io`/`HostKeyUntrusted`/`HostKeyMismatch` — proved by
  `reconnect_with_backoff_exhausted_against_closed_port_fails_closed` in the same
  file).
- **Disconnect vs status classification** (`is_reconnectable`,
  sftp_conn.rs:484-527): only `VfsError::Io` messages are reconnectable, and only
  when they match transport/session markers ("i/o:", "broken pipe",
  "connection reset/aborted", "unexpected eof", "not connected", "session closed",
  "channel closed", "disconnected", "timeout", "senderror", "recverror").
  Explicitly **not** reconnectable: "permission denied", any mapped SFTP status
  (": sftp "), and every non-`Io` variant — `NotFound`, `AlreadyExists`, auth
  rejection, `HostKeyUntrusted`/`HostKeyMismatch`. Table-driven coverage:
  `is_reconnectable_classifies_disconnect_vs_ordinary_errors` (sftp_conn.rs:566).
- **Who retries what**: provider ops (`list`, `metadata`, `open`, …) go through
  `SftpConnection::run_with_reconnect` (sftp_conn.rs:225-237): on a reconnectable
  failure it reconnects and retries the op **once**. Mid-transfer sinks resume
  from their confirmed byte offset (`SftpReadStream::reopen_at_offset`,
  sftp.rs:738-775; the write sink's `reopen_staging_at_offset`, sftp.rs:829-881):
  on a reconnectable chunk error they call `reconnect_with_backoff`, re-seek to
  the confirmed offset and continue; the write sink keeps its staging file on
  reconnectable failure so resume can still publish.
- **Byte-exact transfer-resume guarantee — where tested:**
  - `crates/helm-vfs/tests/sftp_provider.rs` —
    `sftp_connection_reconnect_with_backoff_restores_working_session` (:813),
    `sftp_fixture_disconnect_clients_kills_session_accept_loop_stays_up` (:880),
    `sftp_provider_reconnects_after_disconnect_clients_on_next_op` (:913),
    `sftp_publish_after_reconnect_succeeds_when_rename_already_committed` (:943),
    `sftp_mid_write_disconnect_resumes_staging_and_publishes_full_content` (:994),
    `sftp_mid_read_disconnect_resumes_from_offset` (:1045).
  - `crates/helm-ops/tests/sftp_cross_mount.rs` —
    `local_to_sftp_mid_copy_disconnect_settles_with_matching_bytes` (:133):
    disconnect lands mid-item (`0 < bytes_done < total`), the job still settles
    and destination bytes match the source payload exactly.

## Startup ordering (today: blocking)

`Workspace::restore_session_with_auto_reconnect`
(`crates/helm-core/src/workspace/session_persist.rs:350-397`) runs
`run_auto_reconnect` **synchronously first**
(`crates/helm-core/src/workspace/connections.rs:254-287`), which connects each
`auto_reconnect = true` entry one at a time through the attempt coordinator
(`routed_connect_id`, connections.rs:231-247) and awaits each attempt's terminal
outcome (`wait_routed_attempt`) inside that attempt's own budget
(`ConnectionAttemptKind::budget`: SFTP 60 s, SMB `SMB_INTERACTIVE_MOUNT_WAIT`;
auto-reconnect's SMB path passes the short `SMB_URL_WAIT_BUDGET` handoff). Only
after every flagged entry has settled does `restore_panes`
(session_persist.rs:497-544) open any tab. So today a slow/held saved remote
connect delays *all* local tab restore — this is the exact behavior the
workspace-session delta scenario "A slow remote does not hold local restore"
targets. The attempt machinery itself already runs provider/OS work off the
workspace lock on a named worker (`connection_attempts.rs` module doc, :14-29);
what is missing is restore *not awaiting* the remote attempts before opening
local/catalogue tabs.

## Remote/local collision guards

- `Workspace::register_remote` (`crates/helm-core/src/workspace/locations.rs:555-574`)
  mounts the provider at the Location's root VPath and records it in
  `remote_locations`; re-registering the same id unmounts first.
- `MountTable::resolve` (`crates/helm-vfs/src/mount.rs:66-100`) picks the
  **longest whole-segment** mount prefix (`is_segment_prefix`, mount.rs:216-220 —
  no string-prefix false positives; tests at mount.rs:775, :805).
- Restore guard for the `/remote/sftp` namespace (`open_restored_tab`,
  session_persist.rs:546-662): a saved path under the core-owned
  `/remote/sftp` prefix opens **only** when a registered remote Location covers
  it by whole segments (`is_reserved_sftp_path` :687, `path_has_prefix` :692);
  otherwise the tab falls back to the caller's safe root and a bounded,
  secret-free `SessionTabRestoreFailure` is recorded — a local directory at the
  same VPath is never opened (`open_sftp_session` :664-685 additionally refuses a
  non-SFTP provider resolution). Typed-identity routes go through
  `resolve_remote_route` (session_persist.rs:723+), which matches only
  authoritative mounted locations. Existing proof:
  `crates/helm-core/tests/remote_pane_identity.rs`
  (`missing_sftp_mount_refuses_a_same_shaped_local_path_and_reports_the_fallback`,
  `registered_but_unmounted_sftp_path_cannot_fall_through_to_local_data`,
  `nested_local_mount_cannot_shadow_a_registered_sftp_provider`).

## Restore report

Restore issues are collected in `WorkspaceRestoreReport`
(session_persist.rs:48-88): `auto_reconnect: AutoReconnectReport`
(per-nickname failures) plus `tab_failures: Vec<SessionTabRestoreFailure>`
(pane, tab index, saved path, secret-free reason). `failure_messages()` renders
one bounded, product-language line per failure; the desktop shell surfaces these
through its diagnostics. There is no Unavailable route state today: a failed
remote tab is reported **and** redirected to the safe root.

## Held failing tests added by this task

New file `crates/helm-core/tests/remote_recovery_held.rs`, all
`#[ignore = "workspace-network-recovery group N lands this"]`:

1. `slow_remote_connect_does_not_hold_local_restore` → workspace-session
   scenario "A slow remote does not hold local restore" (lands with group 3, task 3.1).
2. `unavailable_restored_remote_tab_refuses_stale_file_actions` → frontend-api
   scenario "Unavailable route rejects stale file actions" (lands with group 2, task 2.1).
3. `deliberate_disconnect_retains_destination_intent_without_reconnect` →
   remote-recovery scenario "Deliberate disconnect" (lands with group 2, task 2.5).
