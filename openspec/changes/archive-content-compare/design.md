## Decisions

The command is a thin entry over `sync.start`: it opens each selected archive through the existing archive provider as a comparison root, in the active and opposite positions, and forces `by_content = true` and `ignore_date = true`. No new comparison engine.

Archive member reads that fail because of encryption or an unsupported method are classified as unverified with the reason. They count as incomplete coverage, which already blocks deletions in sync apply.

Selections other than two archives, or one archive and one folder, are refused with a reason. Nested archives are compared as files, not opened recursively.
