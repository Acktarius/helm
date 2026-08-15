## 1. Responsive desktop regression fix

- [x] 1.1 Add a source regression guard for an explicit shrinkable root grid track and confirm it fails before the production change.
- [x] 1.2 Define the root app column as `minmax(0, 1fr)` and pass the focused frontend regression tests.
- [x] 1.3 Add and run a focused real-WebKit geometry scenario proving the app, pane row, panes, separator, and function-key bar fit the opening viewport.
- [x] 1.4 Run frontend tests, typecheck/build, and the original native-resize measurement loop; record any unrelated pre-existing failures separately.
