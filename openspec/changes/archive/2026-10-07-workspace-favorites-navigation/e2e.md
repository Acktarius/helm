# Implementation product-loop outcome

Outcome: **passed** for the shared CLI and Windows native desktop paths listed
below. Production visual acceptance was delegated by the user and recorded on
October 7, 2026; independent Forge review is READY and archive closure completed
the same day (ADR-0119, ADR-0120).

- CLI management, migration/restart, all destination modes, recents/search/pages,
  explicit paths/completion cancellation and pick-only resolution are exercised
by eleven `hotlist_persistence` tests. They assert persistent IDs/order/revisions,
  exact listings and unchanged source/disk state.
- Fresh-process SFTP reconnect reaches an exact deep fixture marker after a
  saved connection rename and changed runtime mount identity. Core and native
  shared recovery also cover trust/sign-in, forgotten references and separate
  connection/favorite persistence outcomes.
- The real Tauri/WebView2 driver asserts every GUI entrance, stable save/restart,
  dirty conflicts/Undo, pane/tab intent, keyboard/IME/completion, accessible
  selected targets, focus restoration and absorbed outside file clicks.
- Large fixtures prove one bounded frontend window and matches beyond the first
  page. Core provider counters, blocked workers and a dispatched copy/listing
  prove the corresponding cached/off-lock seams.

Receipts, executable hashes, timings, captures, review corrections, prior issues
and platform limits are in the [implementation evidence](../../../../design/workspace-refresh/evidence/workspace-favorites-navigation/README.md).
Screen-reader speech, OS per-monitor DPI transitions, Linux/macOS native UI,
live SMB and soak runs are not claimed. Emulated device scale/enlarged text are
documented separately from those limits.

Task 8.3's composition acceptance is recorded in the evidence README. Fresh
October 7 Forge loops passed eleven CLI tests, 78 local native checks and ten
remote native checks. Task 8.6 completed independent review, archive and ADR
judgment; no pixel regression golden is claimed. The current source-built native
binary SHA-256 is `1220ce3f7c5839d513e41d0412e5a0c8797e34a99053b201d3093c723cc91916`.
The latest warm picker/search p95 is 92.2/38.4 ms against proposed 100/50 ms
goals; earlier 124.3/46.3 and 136.2/50.4 ms runs retain the variance caveat.
The current complete loop uses source-built CLI override and unique fixture-owned
WebView2 profiles, with real launch probes and actual profile contents recorded.
Both latest native cleanups retained exact S: fixture paths after EPERM. The
Locations-to-palette harness awaits complete native dismissal without changing
production keyboard behavior, assertions or timeouts.
