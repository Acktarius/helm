## Decisions

Discover the worktree root from the local pane path. Run Git directly on a background worker with optional locks disabled. Parse NUL-delimited porcelain v2 records, retaining both index and worktree columns and both rename paths.

Share status by worktree root and apply completed scans only when their generation still matches. Bound the rows sent to clients to the requested page. Keep ordinary directory listings independent. Navigate through the owning pane only when the target still exists.

Persist Git under the typed `[vcs]` settings section. Existing files use the provider default when the section or key is absent. Each future provider owns its own key and installed check. Each workspace entry point checks the preference before it schedules provider work. Disabling drops the view and cache so completions from a previous enable period are inaccessible. Installed checks inspect the executable search path without running the provider.

Canonicalize discovered roots and strip inherited repository redirection from the Git child. Force rename detection. Keep the last successful page with refresh or failure state. Retain four recent worktrees, with one active status process and at most one queued scan per retained worktree. A view keeps its visible path mapping independently of the canonical scan key. Cancel active work on disable and enforce a 30-second child deadline. On Windows the child and its descendants run in a private hidden job. On Unix they run in a private process group.
