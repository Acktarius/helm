## Decisions

`exec` allocates a session like `managed env`, starts the command with `KILL_ON_JOB_CLOSE` on Windows or in a new process group on POSIX, forwards signals, waits, then terminates only processes still in that job or group, writes `ended` and the exit code to the lease, and exits with the command's code. If the command breaks away from the job, the lease records that the end could not be confirmed and the session stays open for planning.

Project rules use the same discovery as `project-places`: nearest `.helm/managed.toml`, bounded size, repo-relative literal paths, no `..`, no absolute paths, no links. Allowed keys are folder labels with a kind, profile recommendations, longer retention and `never_touch`. Any other key rejects the whole file with diagnostics and the project contributes nothing. Project labels apply only inside configured roots; outside them a project file has no effect. The report names the project file for every rule it contributed.
