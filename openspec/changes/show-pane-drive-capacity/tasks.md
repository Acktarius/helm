## 1. Shared pane-capacity contract

- [x] 1.1 Add failed-first core and headless CLI product tests for one cached longest-prefix Location match supplying pane capacity, unknown/non-local capacity staying absent, and no location refresh; implement the optional atomic `PaneChromeSnapshot` capacity mapping from one core match.
- [x] 1.2 Add failed-first API serialization/schema tests for the optional atomic pair, deliberately update the schema snapshot, and regenerate the desktop TypeScript contract.
- [x] 1.3 Update every remaining Rust/TypeScript shared-shape consumer and pass focused compile, format, and Clippy checks.

## 2. Desktop capacity strip

- [x] 2.1 Add failed-first pure presentation tests for binary used/free copy, clamping, zero totals, unavailable capacity, and narrow-pane copy; implement the minimal presentation model.
- [x] 2.2 Add failed-first component/source wiring and real-WebKit assertions, then render one fixed-height capacity strip below each pane breadcrumb with semantic meter text and active/inactive visual states.
- [x] 2.3 Add failed-first responsive/layout coverage, implement the existing 30rem container adaptation, and prove both pane strips remain aligned and outside virtualized rows.

## 3. Product proof and verification

- [ ] 3.1 Run the headless CLI workspace acceptance proving a nested pane-chrome query reports deterministic serving-location capacity through the production query path.
- [ ] 3.2 Run the dedicated real Tauri/WebKit acceptance proving two rendered strips, known capacity text and bounded fill, unavailable alignment, and splitter-driven narrow copy.
- [ ] 3.3 Run the executable product loop, affected package tests, full workspace tests, frontend tests/typecheck, formatting, Clippy, OpenSpec validation, and deliberate schema/diff review.
