# Reconciliation — workspace-network-recovery (task 1.1)

Checked 2026-09-14. `openspec validate workspace-network-recovery --strict` → exit 0
("Change 'workspace-network-recovery' is valid"), before and after this write-up.

## Predecessor: 2026-09-13-workspace-network-browser

- **Complete:** `tasks.md` has 24/24 boxes checked, 0 unchecked. Archived at
  `openspec/changes/archive/2026-09-13-workspace-network-browser/`.
- **Synced:** every delta requirement heading appears verbatim in the main specs —
  `workspace-session` (typed routes, per-tab history, catalogue-refusal and
  no-filesystem-restore requirements), `frontend-api` ("Network catalogue and pane
  routes cross the API as bounded typed data"), `helm-cli-ls` ("CLI drives network
  catalogue routes through production commands"), `session-store` (versioned store),
  `network-browser`, `network-share-controls`, `desktop-playwright`.
- **Drift found:** none. This change's deltas that build on browser behavior
  (typed routes, catalogue file-action refusal in the `frontend-api` delta's
  "Unavailable route rejects stale file actions") match the shipped main-spec
  wording.

## Predecessor: 2026-09-14-workspace-network-connections

- **Complete:** `tasks.md` has 28/28 boxes checked, 0 unchecked. Archived at
  `openspec/changes/archive/2026-09-14-workspace-network-connections/`.
- **Synced:** `connection-manager` main spec contains the stable-opaque-ID /
  nickname-identity / migration-rename requirements; the new capabilities
  `connection-attempts` ("Core owns bounded observable connection attempts"),
  `assisted-network-mount` and `desktop-connections` exist under `openspec/specs/`
  with the archived requirement headings. `frontend-api`, `helm-cli-ls`,
  `desktop-playwright` deltas are likewise present.
- **Drift found:** none. This change's `connection-manager` delta ("Auto-reconnect
  on workspace open", MODIFIED) reuses the main spec's exact scenario names
  ("Flagged entries connect on open", "Already-mounted SMB remount is not a
  reconnect failure", "Reconnect precedes session tab restore", "Failed reconnect
  stays visible and non-fatal") and only rewords the SFTP-before-restore sentence
  into the intended nonblocking behavior — that rewording is the change itself,
  not drift.

## Delta consistency (this change)

- Every MODIFIED requirement heading in `specs/*/spec.md` exists verbatim in the
  matching main spec (`workspace-session`, `connection-manager`, `desktop-shell`
  ×2, `desktop-connections`, `remote-connect`).
- Every delta scenario that modifies an existing behavior uses the main spec's
  exact scenario name; new scenarios ("A slow remote does not hold local restore",
  "Stop a shared retry") sit inside MODIFIED requirements as additions, which is
  legal delta form. The previously flagged stale scenario name in
  `specs/workspace-session/spec.md` was already fixed by the coordinator; the
  current name matches the main spec.
- `remote-recovery` is a legitimately new capability (the Unavailable concept is
  introduced here); cross-delta references to "Unavailable" in `workspace-session`,
  `frontend-api`, `connection-manager` and `desktop-shell` are consistent with it.

**Corrections made: none.** No re-scoping required.
