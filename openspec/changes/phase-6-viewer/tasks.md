## 1. Viewer engine (core)

- [x] 1.1 Add `viewer` module: ViewerSession, modes (Text/Hex/Image/Auto),
      encoding enum, bounded chunk reads via `ReadHandle` (no `read_to_end` on
      product path); FakeVfs unit tests for open/refuse-dir
- [x] 1.2 Text windows: sparse line-offset index, re-open/skip, UTF-8 / lossy
      encoding report; large FakeVfs zeros prove bounded buffers
- [x] 1.3 Hex windows: fixed-stride dump rows with offset/hex/ASCII
- [x] 1.4 Image sniff: magic + dimensions (PNG/JPEG minimum); optional small
      preview threshold; metadata-only above threshold
- [x] 1.5 Best-effort syntax spans for a short extension list on text windows

## 2. Workspace commands + keymap

- [ ] 2.1 Register `view.open|close|set_mode` (+ `view.goto` if needed) in
      catalog/args; workspace handlers; query view window API / helm-api shapes
- [ ] 2.2 Bind `F3` → `view.open` in default keymap; update snapshots
- [ ] 2.3 Integration tests: open/close/mode switch; window paging

## 3. helm-cli product loop

- [ ] 3.1 Add `helm-cli view` (alias `viewer` OK) + workspace `exec view.*` /
      `query view` as needed
- [ ] 3.2 Add `scripts/e2e-viewer.sh` (text + hex + image meta + large-file
      bound)
- [ ] 3.3 Wire `spine.json` + `e2e.json`; product-loop acceptance green
      `forge e2e run`

## 4. Docs, ADR, MVP-PLAN

- [ ] 4.1 Document view CLI + F3 in `docs/running-helm.md`; update
      `docs/MVP-PLAN.md` Phase 6 slice 6b notes
- [ ] 4.2 Draft ADR (streaming ViewerSession; no full-file load; re-open/skip;
      VFS-generic) + index / AGENT-INDEX row
- [ ] 4.3 Docs checked against implementation; e2e confirmation at verify
