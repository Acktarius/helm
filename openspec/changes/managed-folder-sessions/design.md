## Decisions

A profile file has `version`, `id`, `description`, optional `detect` file names, an `[env]` table and `[[folder]]` entries with a repo-relative `path` and a `kind`. Bundled profiles are compiled in. A user file with the same id replaces the entire bundled profile. Only profiles listed in `managed.toml` contribute environment values. `profiles list --repo` shows detection and advisory folder labels with resolved paths, kinds and existence. Labels grant no authority over folders. Applying profile labels in managed-folder reports is deferred.

Templates are expanded from the fixed vocabulary and nothing else. Expanded paths must stay inside a managed root; an unknown placeholder, a path escaping its root, or a reserved variable (`PATH`, `HOME`, `USERPROFILE`, `SystemRoot`, `COMSPEC`, `SHELL`) rejects the profile. Profiles have no keys for programs, arguments or hooks; unknown keys are rejected.

`{worktree_hash}` is a short stable hash of the canonical worktree path, so each worktree gets its own Cargo target folder while compiled crates can still be shared through a cache tool such as sccache.

A session folder is a `tmp`-kind child of an allocate root, created before `env` returns, with a lease carrying the session id, producer and the calling process id and start time. Output for each shell is quoted for that shell; `json` returns the folder and variables for hooks that set the environment of child processes directly. Helm never edits shell profiles or agent settings; docs show how to call `env`.

`close` stamps `ended` in the lease. Sessions without `ended` are treated as possibly running by later cleanup.
