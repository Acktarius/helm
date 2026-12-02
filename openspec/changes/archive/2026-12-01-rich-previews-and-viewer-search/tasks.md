## 1. Viewer regex search and Markdown/CSV engines (`helm-core`)

- [x] 1.1 Extend `ViewerSession` search with `regex: bool` and `case_sensitive: bool` (linear-time `regex` bounds, invalid-pattern refusal, window match highlights); verify `cargo test -p helm-core viewer`.
- [x] 1.2 Implement bounded, XSS-safe Markdown block parser (recording crate evaluation against `docs/tech-stack.md`) and streaming windowed CSV/TSV table reader in `helm-core`; verify unit tests cover unsafe HTML stripping, oversized fallback, quoted fields, and zero full-file load on large CSV fixtures.

## 2. Bounded PDF preview port

- [x] 2.1 Evaluate cross-platform PDF rendering options (pure-Rust vs OS native adapters), record an ADR on the dependency/security boundary, and implement `PdfPreviewPort` with page-at-a-time rendering, memory/timeout caps, cancellation, and corrupt/encrypted fallback; verify with hostile PDF fixtures in `cargo test -p helm-core`.
- [x] 2.2 Add additive `helm-api` types and update schema snapshots; verify `cargo test -p helm-api`.

## 3. CLI, Desktop, TUI, and docs

- [x] 3.1 Extend `helm-cli view` with `--regex` search and `--mode markdown|table|pdf --page N` flags and integration tests in `cargo test -p helm-cli`.
- [x] 3.2 Regenerate desktop API types and implement desktop F3 / Quick View regex toggle, typed Markdown renderer, virtualized CSV grid, and PDF page canvas; verify Vitest tests, contrast gate, row-motion gate, and `vite build`.
- [x] 3.3 Implement TUI regex search toggle and Markdown/CSV table rendering in `apps/helm-tui`; verify `cargo test -p helm-tui`.
  The full native Windows package passed, including the terminal rich-viewer flow and the Commands screen test for a visible command without a shortcut.
- [x] 3.4 Update `docs/user-guide.md` and `docs/roadmap.md` (R3); verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
  Windows verification covered all workspace packages, including 108 non-soak CLI integration targets. After the folder-retry correction, the complete CLI rerun passed all seven batches, including the library, binaries, and all 108 non-soak integration targets. Workspace Clippy, formatting checks for all nine packages, and the CLI viewer product loop passed.
- [x] 3.5 Add continuous desktop PDF scrolling with at most three adjacent page rasters, visible-page render priority, and file retargeting. Verify F3 and Quick View scrolling in both directions, page controls, and raw search with frontend regressions and the native Windows viewer fixture.
  Windows WebView2 verified wheel scrolling, page jumps, bounded canvases, and file switches on a nine-page fixture in both views. The standalone executable also displayed opaque white paper on all three pages of the reported document in Quick View.
  On December 2 the [Windows acceptance run](windows-viewer-acceptance.json) passed on the archived revision, including the failed-page slot and continued navigation in the native viewer.
