## Why

Operations History is the record of what Helm did to your files, but today it keeps only the newest 50
finished jobs for 14 days, cannot be narrowed to "what failed" or "what touched this folder", and has
no way to act on a row. The most common next step after a failed copy or delete — try the failed
files again — needs the user to rebuild the selection by hand, and after a restart Helm no longer even
knows which files failed.

## What Changes

- Failed files are remembered: every finished job with failures keeps its failed items (source,
  target, reason; at most 1,000 per job) durably, through restart and compaction, in a new journal
  format version. Recovered jobs show their errors again instead of an empty list.
- History retention becomes two user settings, `history.keep_days` (default 90, `0` = no age limit)
  and `history.keep_jobs` (default 1,000), replacing the fixed 14 days / 50 jobs. Lowering either one
  removes old entries when saved; a dry run first says how many.
- History can be filtered by status (All / Problems / Completed / Cancelled), operation type and path
  text. Filtering and per-status counts are computed in core, on the History window query.
- History rows carry their operation type, source and destination, and retry availability, and the
  desktop and TUI group them under day headings (Today, Yesterday, weekday, date).
- New row actions: **Retry failed** starts a new linked job of the same operation with only the
  failed items; **Show source** / **Show destination** open the folder in a pane with the cursor on
  the file.
- Desktop History is redesigned around a filter strip, sticky day headings, two-line rows, an
  always-visible Retry on failed rows with a peek at the first failures, and row keys
  (Enter, R, S, D, Del, /). TUI gets the same filters and actions in compact form.
- helm-cli: `queue history` (filters, `--json`), `queue retry <job> [--dry-run]`,
  `queue reveal <job> --source|--destination [--pane]`, `settings set history.keep_days|keep_jobs`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `queue-persistence`: failed items are journaled and survive compaction under a new format; the
  compaction limits come from a retention policy instead of fixed constants.
- `operation-engine`: retry of a finished job's failed items as a linked job; History inspection
  filters by status, type and path with per-status counts; retention applies when settings change.
- `frontend-api`: History window filter and counts; `JobInfo` type, paths, retry availability and
  retry links; `RetryFailed` command; `queue.retry_failed` and `queue.reveal` commands.
- `queue-ui`: desktop History filter strip, day headings, row actions, keys and empty states.
- `helm-tui`: Jobs History filters, day headings and Retry / Show actions.
- `settings-store`: `history.keep_days` and `history.keep_jobs`.

## Impact

- `crates/helm-ops`: journal format version, `FailedItems` record, `RetentionPolicy`, recovery of
  errors, retry request rebuild, filtered terminal window.
- `crates/helm-api`: additive query/command/type fields; public API snapshot updated.
- `crates/helm-core`: dispatch for retry and reveal, settings section, command catalogue entries.
- `apps/helm-cli`, `apps/helm-desktop` (Rust shell + SolidJS queue drawer, Settings → General),
  `apps/helm-tui`.
- Docs: `docs/user-guide.md`, `docs/running-helm.md`, `docs/agent-settings-guide.md`;
  `design/workspace-refresh/OPERATIONS.md` line "No automatic history deletion or new retention
  setting" is superseded; a note in `openspec/changes/elevated-operation-retry/design.md` that
  durable failure records now exist.
- Older Helm builds refuse a journal written in the new format, as with every earlier format change.

## Decision record

This change is recorded as ADR-0177 (docs/adr/0177-history-keeps-failed-items-and-retries-them-as-linked-jobs.md).
