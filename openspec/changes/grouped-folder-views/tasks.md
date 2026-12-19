## 1. Core and API
- [x] 1.1 Add grouped projection, summaries and folding commands, retaining Timeline order and tab isolation.
- [x] 1.2 Cover bounded windows, filtering, cursor and selection through core and CLI.

## 2. Desktop and delivery
- [x] 2.1 Add the picker and shared virtualized collapsible headings with group controls and footer.
- [x] 2.2 Verify desktop integration, documentation and release. Address Neon review.

## Verification

- The CLI workspace loop switched layouts, grouped by extension and size, folded individual groups and the whole listing, and restored the original name order.
- Windows release desktop tests used an isolated WebView2 profile. In a 323-entry folder, headings stayed pinned, rows did not overlap at the top, and keyboard navigation skipped folded files. The other pane stayed in Details.
- A second run crossed 99 consecutive folded headings with Home and switched from Details to 100 groups while scrolled down. The viewport remained populated.
- Neon reviewed the implementation. Regression tests cover folded roots without a file target, streamed group totals, initial Timeline dates, favorite sorts, and keyboard scrolling.
- The production frontend build, focused desktop tests, Rust checks and Clippy passed. The full panel run had one unrelated existing failure in fileRowHoverStyles.test.ts, which expects an older hover selector.
