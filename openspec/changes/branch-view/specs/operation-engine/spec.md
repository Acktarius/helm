## ADDED Requirements

### Requirement: Copy and Move optionally preserve relative paths from a base root
`JobRequest::Copy` and `JobRequest::Move` SHALL accept an optional `preserve_relative_root: Option<VPath>`. When set, each source path strictly under `preserve_relative_root` SHALL be placed at `<dest>/<relative_path>`, creating missing intermediate directories through the ordinary engine directory-creation and undo-receipt path. A source outside `preserve_relative_root` MUST be refused as invalid input before mutating the destination.

#### Scenario: Relative-root copy creates intermediate directories and stays undoable
- **WHEN** a Copy job runs with `preserve_relative_root = /src`, source `/src/a/b/file.txt`, and dest `/dst`
- **THEN** `/dst/a/b/file.txt` is published and a subsequent `file.undo` removes the created file and directories cleanly
