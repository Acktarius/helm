## 1. Core and API

- [x] 1.1 Add Timeline ordering, window groups, command and CLI tests.
- [x] 1.2 Verify local calendar boundaries, navigation, marks and sort restoration.

## 2. Desktop and delivery

- [x] 2.1 Render Timeline in the pane picker and listing and update guides.
- [x] 2.2 Verify desktop behavior, snapshots, lint and Windows release.

## Verification

- The CLI product loop verified grouping, modification order, cursor identity and restoration of the previous order on disk.
- Windows release e2e verified the picker, local periods, marks, keyboard navigation, returning to Details and leaving Timeline through an explicit sort. A 150-file folder kept the current period visible after scrolling.
- Calendar, incremental listing, automatic view, terminal, API and command snapshot tests passed. The focused desktop suite, production build, text fit, gated contrast checks, formatting and Clippy passed.
