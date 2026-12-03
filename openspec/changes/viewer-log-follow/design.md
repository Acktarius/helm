## Decisions

Follow is driven by the local provider's watch on the containing folder plus a low-frequency size check, both bounded. Each check compares size and file identity. Growth appends windows; a smaller size means truncation; a changed identity under the same name means rotation. Both restart the session at the new content and report what happened.

Following stops when the user scrolls away from the end, and resumes when the cursor returns to the last line or the user re-enables it.

Non-local providers support follow only if they report watch support; otherwise the mode is unavailable with a reason.

The line filter reuses the viewer's bounded regex engine. It scans forward in chunks, keeps a bounded index of matching line offsets, and extends that index as the file grows. It reports partial coverage while scanning, and a final count when done.

On Windows the viewer opens local files with read, write and delete sharing so it never blocks the writer, rotation or cleanup.
