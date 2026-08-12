## ADDED Requirements

### Requirement: Real WebKit proves live pane chrome
A dedicated real-webview fixture/spec SHALL prove fixture-derived sort toggles/row order, nested navigation/breadcrumb return, Ctrl+F live filtering with exact-window `N matches`, Escape clear/row-focus return, and local Location opening. It SHALL assert the exact pane-labelled native sort group/buttons (`aria-pressed`, direction names/indicators, no `aria-sort`), breadcrumb nav/current location, pane-labelled search, one polite region per pane with unchanged-announcement suppression, failure alert contract where observable, and actual WebKit focus. The spec SHALL use only production UI/plugin calls sequentially, fail closed on placeholders, and MUST NOT access core or bridge directly.

#### Scenario: Fixture drives domain and accessibility effects
- **WHEN** the dedicated spec drives both panes' controls
- **THEN** DOM observations prove fixture row ordering, path, exact-window count, cleared filter/focus, opened root, and required real-WebKit attributes

#### Scenario: Lifecycle edge states stay out of real-WebKit fixture
- **WHEN** Streaming/Slow/Failed precedence needs deterministic coverage
- **THEN** pure state tests provide it without a deterministic slow/failure provider in WebKit

### Requirement: Product-loop build selects the instrumented release binary
The change `e2e.json` SHALL run actual CLI-binary integration coverage, build frontend assets, build desktop release with `--features e2e-testing`, then run the dedicated spec against that exact build.

#### Scenario: Stub or stale binary cannot satisfy the loop
- **WHEN** Forge executes the product loop
- **THEN** CLI tests, asset build, and feature-gated release build succeed before the dedicated real-WebKit spec
