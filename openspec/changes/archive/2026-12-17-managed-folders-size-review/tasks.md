## 1. Managed folder size review

- [x] 1.1 Extend the paged report API contract and Rust inventory with optional filtering, ordering and summaries. Verify schema, TUI and CLI workspace behavior.
- [x] 1.2 Implement the approved desktop layout and keyboard actions, preserve review and intake flows, document behavior and verify the product loop.

## Product loop

The CLI workspace integration test queried a real managed root, verified size and name order, measured totals, filtering and one-row windows. The desktop DOM suite exercised selection, keyboard navigation, pin reversal and unfiltered plan dispatch. Windows packaging and TUI compilation are checked during Forge verification.
