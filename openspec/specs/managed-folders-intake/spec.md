# managed-folders-intake Specification

## Purpose
Let users run a bounded discovery scan over chosen folders or drives to find existing build outputs, tool caches, test artifacts, worktrees, and scratch directories, review their sizes and proposed actions, and relocate confirmed folders into a managed root through Helm's undoable Operations queue.

## Requirements

### Requirement: Bounded discovery scan finds candidate folders

Helm SHALL provide an on-demand, cancellable scan over user-selected local folders that identifies candidate directories matching configured tool profiles or known temporary/cache/artifact patterns without modifying any files. Each candidate SHALL report its path, detected kind, matching tool (if any), measured or pending logical size, and recommended action (`move`, `move_and_link`, or `watch_in_place`).

#### Scenario: Scan finds build outputs and test artifacts

- **WHEN** the user runs `helm-cli managed scan <workspace-dir> --json` on a directory containing a Rust `target/` folder and a `playwright-report/` folder
- **THEN** the scan returns both candidates with their sizes, detected kinds (`cache` and `evidence`), and proposed actions without changing any file on disk

#### Scenario: Scan skips already managed roots and protected patterns

- **WHEN** a scan root contains an already configured managed root or a folder matching `policy.never_touch`
- **THEN** the scan skips those subtrees and never proposes moving them

#### Scenario: Scan is bounded and cancellable

- **WHEN** the user scans a large directory tree and cancels mid-walk
- **THEN** the scan stops promptly, returns partial findings marked incomplete, and never authorizes an automatic move

### Requirement: Confirmed intake executes as undoable queue jobs

Helm SHALL relocate or adopt only the specific candidates the user confirms from a reviewed scan plan. Confirmed `move` and `move_and_link` actions SHALL run through Helm's shared Operations queue (`helm-ops`), write a valid `.helm-lease.json` into each relocated folder, and support global Undo (`file.undo`). `move_and_link` SHALL leave a directory junction (Windows) or symlink (POSIX) at the original path when the tool expects the original location and no active redirect replaces it.

#### Scenario: Move and undo a discovered artifact folder

- **WHEN** the user confirms moving a discovered `playwright-report/` folder into their managed root
- **THEN** Helm queues a move job, places the folder under the managed root's `evidence/` subfolder with a valid lease, and running Undo restores the folder to its original path and removes the lease

#### Scenario: Move with link keeps builds working

- **WHEN** the user confirms `move_and_link` on a repo's `target/` folder when no `CARGO_TARGET_DIR` redirect is active
- **THEN** Helm moves the folder into the managed root's `cache/` subfolder, creates a directory junction or symlink at the original `target/` path, and refuses if files are open or locked

#### Scenario: Watch in place adopts without moving

- **WHEN** the user confirms `watch_in_place` for a candidate folder
- **THEN** Helm leaves the folder at its original path and records an explicit observation entry without moving or deleting files
