## Context

Windows drive paths already have a direct route to the local provider. Explicit SMB connections use workspace mounts, while Explorer can provide paths to shares that are absent from those mounts.

## Decisions

- Give native UNC sources a reserved Windows VFS path prefix. Resolve each path through a local provider rooted at its exact server and share. Standard and extended UNC forms resolve to the same source.
- Resolve these routes as part of Windows platform routing. Creating a route makes no filesystem calls and leaves the workspace's explicit mounts and undo identity intact. File access runs on the existing queue worker.
- Keep path validation and check the projected source round trip. Device paths, URLs and dot segments are refused, and explicit workspace mounts still take precedence.

## Verification

Exercise Windows path projection without contacting a share. Reproduce the clipboard import through the CLI against a temporary ZIP on a reachable Windows SMB share, then check that both the original and the copied bytes are intact.
