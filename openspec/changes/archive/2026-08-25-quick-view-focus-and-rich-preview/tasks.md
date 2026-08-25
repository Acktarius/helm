## 1. Core: highlighting, document kinds, system-open

- [x] 1.1 Extend `crates/helm-core/src/viewer/syntax.rs` with the 11 new
  extensions and the shared numeric-literal matcher; add
  `ViewSyntaxKind::Number` to `helm-api` (additive) and regenerate the
  public schema snapshot deliberately; unit tests per language family and
  for number spans
- [x] 1.2 Add curated document-kind detection at viewer open and surface
  `document_kind` on view/quick-view answers (`helm-core` +
  `helm-api` wire field + snapshot); tests: pdf kind reported, txt none,
  mode resolution unchanged
- [x] 1.3 Add `file.open_system`: catalog entry + args schema
  (`command-registry` delta), workspace dispatch resolving cursor or
  explicit path, `helm-platform` detached opener spawn (xdg-open/open/cmd
  start; quoting-safe, unit-tested with spaces), typed errors for
  non-local paths and spawn failure, `helm-cli` exposure; tests fake the
  spawn like external-editor's

## 2. Frontend: focused quick view + document card

- [x] 2.1 Focused quick view: make the quick-view `FilePreview` focusable;
  click-to-focus with selected styling (existing active-pane tokens);
  `keys/keyboardRoute.ts` bypass for nav keys when the focused target is
  inside the quick-view preview; Esc/Tab swallowed and returning focus to
  active pane rows; focus restored on quick-view toggle-off; vitest
  routing tests for focused, unfocused, and exit paths
- [x] 2.2 Document card in the shared preview surface (type label, name,
  size, "Open in system viewer" button dispatching `file.open_system`;
  auto-resolved sessions only, explicit hex unaffected) +
  `file-preview__seg--number` styling with `--syntax-number` tokens in
  both themes and contrast-gate list entries; vitest for card presentation
  logic

## 3. Acceptance

- [x] 3.1 Playwright spec: click quick view → PageDown scrolls preview and
  panel cursor is unchanged; Esc returns keys to the panel (Down moves
  cursor); unfocused Down still moves the cursor; `.pdf` fixture shows the
  document card; run against the real webview harness
- [x] 3.2 Update `spine.json`/`e2e.json` for the change, run the product
  loop green, and refresh `docs/running-helm.md` (quick-view keyboard
  behavior + open-with-system command)
