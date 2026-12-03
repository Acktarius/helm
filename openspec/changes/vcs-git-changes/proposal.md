## Why

Inspect pending Git work across a repository without leaving Helm.

## What Changes

Add a read-only, paged Git changes view to the desktop, terminal, and workspace CLI. Use installed Git for discovery and status. Persist an independent Git toggle, provisionally off by default. SVN is deferred and will have its own toggle.

## Capabilities

### New Capabilities

- `vcs-git-changes`: Worktree-wide Git status, refresh, and navigation.

## Impact

Shared workspace state and all three frontends consume the Git status provider.
