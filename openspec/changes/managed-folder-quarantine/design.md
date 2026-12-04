## Decisions

Quarantine lives in `<root>/.helm-quarantine/<date>/<id>-<name>/`, always on the same volume. Windows publishes the move in one rename using the open source handle. On Unix, Helm first parks the source under an exact private name, verifies its identity there, and publishes it with an atomic no-replace rename. This lets Helm return a replacement at the original name if the source changes during the move. A receipt beside the quarantined folder records the original path, folder identity, plan ID and time. The pending receipt also records the Unix staging path for crash recovery. Quarantine frees no space until purge. Reports show quarantined bytes separately.

`apply` refuses an expired plan or one whose configuration revision differs from the current one. For each folder it takes the folder's lock, reruns every planner check, confirms the folder identity matches the plan, journals the intent, then renames. On Windows a failed rename (open handle) skips the folder with an in-use reason; Helm never retries with force and never kills a process.

Each move is an `operation-engine` job, so progress, cancellation, history and undo are the existing ones. After a crash, startup reconciliation finds journaled moves and completes or reverts them by identity.

`purge` builds its own plan from quarantine receipts and reruns the link and identity checks. It requires an explicit confirmation flag for permanent delete. `--trash` uses `os-trash` and is reported as not freeing space until the trash is emptied.
