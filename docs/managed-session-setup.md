# Managed sessions in shells and agents

Set `sessions.root` to an allocate location before starting a session.
Use `helm-cli managed profiles list --repo .` to check which tools are detected,
then enable the profiles you want. Supply `sessions.caches` or `sessions.scratch`
if an enabled profile needs it. See [running Helm](running-helm.md#start-a-tool-session).

## Shells

Run these examples from the worktree you want to use. Apply assignments only
after `helm-cli` succeeds. When the work ends, use the session ID exported in
`HELM_SESSION_ID` to close the folder note.

### Bash and Zsh

```sh
helm_assignments=$(helm-cli managed env --shell bash --repo "$PWD" --pid "$$") &&
  eval "$helm_assignments"
# After the work ends:
helm-cli managed close "$HELM_SESSION_ID"
```

### Fish

```fish
if set helm_assignments "$(helm-cli managed env --shell fish --repo "$PWD" --pid $fish_pid)"
    eval "$helm_assignments"
end
# After the work ends:
helm-cli managed close "$HELM_SESSION_ID"
```

### PowerShell

```powershell
$helmAssignments = helm-cli managed env --shell pwsh --repo . --pid $PID
if ($LASTEXITCODE -eq 0) {
    Invoke-Expression ($helmAssignments -join "`n")
}
# After the work ends:
helm-cli managed close $env:HELM_SESSION_ID
```

### Command Prompt

Use a Command Prompt with delayed expansion off (`cmd /V:OFF`).
Helm refuses cmd output if any value includes a percent sign, a double quote
or a line break. Use the PowerShell or JSON output for those paths.

```bat
set "helm_assignments=%TEMP%\helm-env-%RANDOM%-%RANDOM%.cmd"
helm-cli managed env --shell cmd --repo . > "%helm_assignments%" && call "%helm_assignments%"
del "%helm_assignments%"
set "helm_assignments="
rem After the work ends
helm-cli managed close "%HELM_SESSION_ID%"
```

### direnv

Add these lines to the worktree's `.envrc`, then run `direnv allow` from the
worktree. Each reload can start a new session. Close the current session from
the shell before leaving the directory or reloading it.

```bash
helm_assignments=$(helm-cli managed env --shell bash --repo "$PWD" --producer direnv) || return
eval "$helm_assignments"
```

## Agent hooks

`managed env --shell json` returns the session ID, folder, `env` map and a
list of skipped profiles with reasons. A hook or launcher can pass the map
directly to child processes. These examples go in your own project's launcher
or hook configuration.

### Claude Code

Register a command hook for `SessionStart` that runs this Bash script.
It writes the assignments to the environment file Claude Code loads for
later shell commands. [Claude Code hook reference](https://code.claude.com/docs/en/hooks#persist-environment-variables)

```bash
#!/usr/bin/env bash
set -eu
: "${CLAUDE_ENV_FILE:?Run from a Claude Code SessionStart hook}"
helm_assignments=$(helm-cli managed env --shell bash \
  --repo "${CLAUDE_PROJECT_DIR:-$PWD}" --producer claude-code)
printf '%s\n' "$helm_assignments" >> "$CLAUDE_ENV_FILE"
```

### Codex

Start Codex from a shell after applying the Bash or PowerShell assignments.
A Codex `SessionStart` command hook can tell the agent which folder the
launcher supplied. Hook output adds context to the session. Set the desired
environment in the launcher before starting Codex. [Codex hooks](https://developers.openai.com/codex/hooks)

```bash
#!/usr/bin/env bash
if [ -n "${HELM_SESSION_DIR:-}" ]; then
    printf 'Use this folder for temporary work: %s\n' "$HELM_SESSION_DIR"
fi
```

### Cursor

Register a `sessionStart` command in `.cursor/hooks.json` that runs this
script in a workspace with `jq` installed. Cursor passes the returned
environment to subsequent hooks. To also pass the variables to tool processes
started outside those hooks, launch Cursor from a shell with the session
environment. [Cursor hook reference](https://cursor.com/docs/hooks)

```bash
#!/usr/bin/env bash
set -eu
command -v jq >/dev/null
session=$(helm-cli managed env --shell json \
  --repo "${CURSOR_PROJECT_DIR:-$PWD}" --producer cursor)
printf '%s\n' "$session" | jq '{env}'
```

## Add a tool profile

Copy the [example profile](../crates/helm-core/profiles/example.toml.example)
to `profiles/example.toml` in the directory that holds your `managed.toml`.
Use an ID that matches the filename. A matching user profile completely
replaces the bundled profile. Each variable is a path starting with
`{caches}`, `{scratch}` or `{tmp}`, followed by an optional path within that
location. Use `{repo}` and `{worktree_hash}` for worktree-specific paths.
Validate the file with `helm-cli managed config validate`, then use
`helm-cli managed profiles enable example`.

When two enabled profiles set the same variable, the later profile in
`managed.toml` supplies the value. The bundled pnpm profile uses the
`pnpm_config_` prefix introduced in pnpm 11. pnpm 10 and earlier use
`npm_config_store_dir`. For those versions, copy the
[bundled pnpm profile](../crates/helm-core/src/managed/profiles/pnpm.toml) to
`profiles/pnpm.toml` in your managed configuration directory and replace its
`[env]` table with the one below. See the [pnpm 11 release notes](https://pnpm.io/blog/releases/11.0#npmrc-is-authregistry-only).

```toml
[env]
npm_config_store_dir = "{caches}/pnpm"
```

## Suggested AGENTS.md block for your repository

```markdown
## Temporary folders and worktrees

- Use one worktree per agent. Start a Helm managed session for that worktree.
- Put temporary test output under HELM_SESSION_DIR. For additional scratch
  work or evidence, use helm-cli managed new with a kind and a short reason.
- Keep filesystem roots free of project output. Close the managed session
  when the task ends.
```
