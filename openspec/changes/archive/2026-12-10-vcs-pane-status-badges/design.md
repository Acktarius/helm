## Decisions

Reuse the pane discovery worker, invalidations and bounded scan cache. Prefer the closest enabled working-copy root and Git at an equal root. Scan SVN status offline and index paths once, giving the folder's own change precedence over descendant counts. Preserve raw Git index and worktree letters in the listing API. The desktop and TUI render each letter with a theme color and retain distinct symbols.

Git's expanded status is needed for file navigation. Ask Git for collapsed untracked directories when a scan contains nested untracked files so a tracked folder with only new changes still gets a count.
