## 1. Directional scroll model

- [x] 1.1 Add failing projection-decision tests for same-listing upward/downward movement, skipped indexes, reversals, unchanged cursors, and changed-listing neutral projections; then expose the movement direction without adding input-mode state.
- [x] 1.2 Add failing pure windowing tests for constant top/bottom four-row anchors across repeated movement, immediate reversal, listing bounds, and short panes; then implement the directional scroll arithmetic.

## 2. Runtime wiring and product proof

- [x] 2.1 Wire the projected movement direction through the shared `FilePanel` cursor effect while preserving same-cursor manual scrolling and neutral initial/listing-change reveal; run focused source/wiring tests.
- [x] 2.2 Extend the real Tauri/WebKit regression with rapid repeated Arrow bursts and reversal, record every landed cursor rectangle, prove constant directional gaps, and run the affected frontend/typecheck/build/release product loop.
