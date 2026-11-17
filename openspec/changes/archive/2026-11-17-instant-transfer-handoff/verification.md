# Phase 2 verification

Final source commits, release binary hash and native measurements are recorded
in e2e.json. Final source is 23110e4d, including renderer refresh fix 60a5266c.
The final path restores preview-side encoding;
confirmation-side preparation (31b9804c) was a measured experiment. Buffer optimization is 04037525, native fact capture is 7ead54df,
and compact persistence is 19062fcf.
Earlier milestones include bef44a25 (refresh-stable capture),
f760636d (prepared admission), 5877a3d8 (safe preview reuse), e7060f75 (shared
native names), a90b1799 (measured encoding/capture work), and 19062fcf (compact
format-7 intent). No combined capture/preview API is shipped.

## Regression evidence

- D6: sort-only generation changes returned StaleCapture before the fix.
  Surviving slots now remain current; removed/recycled chosen identities refuse.
- D5: three previews over 2,000 files performed 6,009 native projections before
  folder-level proof. The strengthened work-count assertion failed first.
- D4: the current successful preview still required provider work at confirmation
  before single-use reuse. The provider-work assertion failed first.
- The native opening work-count check failed first with one generic Workspace
  refresh after F5. The desktop now skips it when only opening a request;
  direct job submissions and accepted-job events keep their refresh paths.
- Native-name clones allocated separate OS strings before immutable shared
  storage; the storage-sharing regression failed first.
- Recycled slots, cursor-only marks, confirmation without preview and recorded
  source freshness exposed gaps during development and failed before their fixes.
- A 4,097-file Move preserves a cursor beyond the 4,096-mark capture cap. A root
  Copy destination verifies the bounded capture's path/outcome reconciliation.
- Compact admission's format-7 assertion failed before compact persistence.
  Tests cover one parent in the intent, exact native values, malformed leaves,
  lazy version declaration, interrupted planning, compaction and history counts.
- Windows initially rejected a virtual provider's literal backslash leaf. Its
  effect test failed before provider-specific validation; native traversal is
  still refused before admission or worker planning. A native drive-relative
  child (C:outside) also failed first and now refuses before acceptance.

## Technical checks

- Operations: 38 unit, 9 exact-transfer, 41 journal and 6 prepared-admission
  tests passed. The final buffer optimization passed the 38 + 6 tests again.
  The earlier 30 observation and 5 independence checks also passed.
- Core: 17 validation, 10 command, 18 recorded-confirmation, 8 alias-transfer
  and 49 reconciliation tests passed across focused runs (102 distinct tests).
  The final confirmation change passed all 53 validation/command/alias/recorded
  cases again after restoring preview-side encoding, alongside all 10 CLI
  copy/move product cases.
- VFS: all 192 library tests passed with shared native names, including exact
  unpaired Windows UTF-16, value ordering/hashing and clone lifetime.
- CLI: 219 library tests and 9 + 12 + 8 transfer/alias/destination integration
  tests passed earlier. The final copy/move target passed all 10 cases,
  including native format-7 directory Copy and Move, unchanged preview journal,
  exact destination bytes and correct source retention/removal.
- Frontend: original transfer behavior is retained. Full npm run build passed
  after regenerating the original schema's bindings, including tsc --noEmit.
  Only existing Vite chunk-size/dynamic-import warnings remain.
  All 115 related gateway/transfer/picker/destination tests passed against the
  restored original transport. After the renderer refresh fix, all 166 focused
  gateway/transfer/picker/destination/keyboard-route checks and the production
  frontend build passed again, with at most two Vitest workers.
- Clippy: six affected packages passed all targets earlier; final core/ops
  libraries passed -D warnings after buffer optimization. Final core/ops/desktop
  libraries passed -D warnings again after restoring preview-side encoding. Touched Rust formatting and strict OpenSpec
  validation passed; final consumer/format checks are recorded in e2e.json.
- The final TUI consumer check passed with the new internal request and journal
  code; no native TUI interaction is claimed.

Cargo ran natively on Windows with at most two workers and two test threads,
with one build/test/lint command active at a time. Long-running soak targets
and Linux/WSL verification were not run.

## Native feedback and rejected approaches

The final fixed five-run sample uses the minimum-of-N estimator required by
docs/benchmarks.md, with median and full spread reported alongside. Every
functional guard and zero-refresh work count must pass in every sample; raw
per-sample latency failures remain in the receipts. These are host-specific
Windows observations, not calibrated reference-machine or cross-session
statistical speedup claims.

The guarded phase2-handoff.js driver measures actual keydown-to-DOM boundaries
with 135,311 chosen files in S:\Archive and destination S:\Test\verify. It
checks the exact source/destination, preserves source location/marks, and cancels
its own job during Preparing. Existing fixture data is retained.

- native-before.json: diagnostic phase-1 binary while Cargo was active;
  1,909 ms readiness, 2,786 ms close, 2,966 ms Preparing. Not a controlled baseline.
- native-after-1.json: full paths prepared before Enter; 1,139 ms readiness,
  118 ms close, 191 ms Preparing. A release-library harness isolated about
  100 ms capture, 725 ms preview, 80 ms reconciliation and 70 ms acceptance.
- native-compact-1/2.json: shared names with expanded compatible JSON;
  224-248 ms readiness, 66-76 ms close, 98-153 ms Preparing.
- native-shared-1/2.json: shared name storage reduced capture to 37-49 ms,
  but readiness remained 214-256 ms; encoding still took 69-83 ms.
- native-prefix-1/2.json and native-prefix-settled-1.json: shared JSON prefix;
  182-243 ms readiness, with some close/Preparing misses. Core boundaries fell
  to 27-31 ms capture, 35-40 ms preview and 16-19 ms finish, but the accepted
  intent still expanded every path into a 12.9 MB record.
- native-prefix-diagnostic.json used Network instrumentation. native-prefix-3.json
  refused setup and is not a timing sample. The driver now awaits the exact
  palette command and each cursor movement before measuring a settled choice.

A combined opening query passed experimental functional checks but was removed
before commit: awaiting provider I/O through CoreCommandGateway.capture would
hold navigation behind a slow probe. Those experimental checks are not claimed
as final implementation evidence. The existing cache-only capture and separate
off-lock validation transport are preserved.

native-before-balanced-1/2/3.json measured 139-178 ms readiness after buffer
reservation, with 55-59 ms close and 114-147 ms Preparing. The release-library
boundary isolated 32-35 ms of queue preparation. A confirmation-side preparation experiment shifted that work from opening
without repeating provider validation, before the renderer refresh was isolated.

old-reader-refusal.json proves the actual format-6 release a90b1799 refuses a
format-7 fixture, disables writes and leaves its journal byte-for-byte unchanged.
Intermediate confirmation-side runs are retained in native-before-refresh-1/2.json,
native-settled-1/2/3.json and native-balanced-*.json. They exposed an unnecessary
post-opening Workspace refresh: CDP traced 13-18 ms validation responses followed
by competing workspace/pane/selection updates. native-refresh-before.json records
the failing one-refresh work count. The final renderer fix skips that refresh. native-confirm-encoding-1/2/3.json
then measured 82-110 ms readiness, but 90-126 ms close and 135-248 ms Preparing.
Keeping encoded admission in preview now uses the opening margin and restores
the stronger Enter path. The temporary repeated-preview queue-id assertion
was retired with that experiment; it is not claimed as final regression evidence.
The driver now observes the isolated session save after its 400 ms debounce; its
earlier fixed 500 ms sleep could race serialization. Final timing receipts and
outcomes belong in e2e.json.

## Downstream scope and limits

The public API and frontend protocol are unchanged. Existing journals remain
readable; a queue accepting a compact intent upgrades lazily to format 7 and
requires the updated engine. Native acceptance is Windows only. Linux/macOS
execution, native TUI interaction, transfer throughput and audit phases 3-6
are not claimed.

## Final Windows release outcome

All five fixed samples passed the strict individual targets, retained all
135,311 source marks and the source location, observed Preparing, cancelled
their own job and made zero Workspace refreshes during opening. The binary
was built from 23110e4d; its SHA-256 and timestamp are in e2e.json.

| Boundary | Minimum | Median | Maximum | Target |
| --- | ---: | ---: | ---: | ---: |
| F5 to usable Copy | 92.2 ms | 104.0 ms | 122.7 ms | <150 ms |
| Valid Enter to closed dialog | 53.5 ms | 59.0 ms | 67.6 ms | <100 ms |
| Valid Enter to Preparing | 105.4 ms | 117.1 ms | 125.6 ms | <200 ms |

Receipts: native-final-1.json through native-final-5.json. The host is a VMware
development guest, not the calibrated benchmark reference hardware. The
minimum-of-N policy is used with the median and spread visible; no reference
performance or cross-session statistical speedup is claimed.

native-early-enter.json also passes: F5 then immediate Enter creates exactly
one job, closes the dialog, preserves the source location/selection, and ends
Cancelled after the driver cancels it. This retains the phase-1 queued-input
behavior. All final 53 core cases, 10 CLI transfer product cases, TUI check,
core/ops/desktop library Clippy and touched formatting passed. The final UI
branch passed 166 frontend tests and the complete frontend build.

## Pre-existing specification lint

The change passed strict validation before archive and all four deltas promoted
successfully. After promotion, transfer-request passes strict main-spec
validation. queue-persistence, vfs-provider and workspace-session return nonzero
only for their pre-existing placeholder Purpose sections. Each Purpose was
compared with HEAD and is unchanged by this change. These unrelated sections
are retained; requirement-length notices are informational.
