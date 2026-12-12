## Verification

- [x] Verify worker order, bulk controls and rejection of stale moves.
- [x] Verify command delivery through the CLI workspace and the API snapshot.
- [x] Verify the strip, drawer and dialog, including live transitions and keyboard input.
- [x] Verify Windows release and capture the outcome.

Windows verification

The CLI workspace kept a conflicted copy parked through pause and resume and rejected a move of a finished job. The engine preserved the interrupted worker and the reordered waiting list. The API snapshot and scoped Clippy checks passed.

The Windows release was exercised with isolated settings and a private queue in WebView2. A single job used a 180 px drawer. Details was checked at 1440 x 890 and 900 x 640. Speed changes, cancellation and dismissal, path navigation, pointer and keyboard reorder, and bulk pause and resume were exercised. All three completed copies matched the source bytes.
