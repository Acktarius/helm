## Decisions

Read the index and `HEAD` versions with `git cat-file` on object IDs resolved from `git ls-files -s` and `git rev-parse HEAD:<path>`, never via a shell. Stream each blob into a size-capped temporary file owned by the session, then hand both sides to the existing `DiffSession`. Text, binary and whitespace options keep their current behavior. Blobs above the cap report the limit instead of diffing. Item 5 (revision browsing) may later replace the temporary files with a revision provider.

Working-tree bytes can differ from the blob through checkout filters and line-ending conversion. The diff labels the working-tree side as "on disk" and offers the ignore-whitespace toggle; Helm never rewrites content.

History uses `git log --follow -z` with a fixed record format and a page size of 50, with rename paths retained per commit. Moving the cursor cancels an outstanding history or blame request before starting another, so cursor movement costs at most one Git process.

Blame uses `git blame --porcelain -L <start>,<end>` for the visible window and is never run implicitly.

The `[vcs] git` preference gates every command, as in ADR-0162.
