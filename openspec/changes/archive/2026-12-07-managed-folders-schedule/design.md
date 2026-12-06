## Decisions

The scheduled task runs `helm-cli managed run-scheduled` as the user, never elevated, with overlapping runs disabled (Task Scheduler `IgnoreNew`, launchd single instance, systemd `Persistent=true` with a lock file in Helm's data directory). Helm writes only its own task, named so `remove` finds it; it never edits other scheduler entries.

`run-scheduled` always writes `last-report.json`. It applies a plan only for roots with `auto_quarantine` and only to folders whose lease has `ended` set, because an open session cannot prove that its workers have stopped. It purges only for roots with `auto_purge`. Every unattended action goes through the same apply and purge code, so checks and undo are unchanged.
