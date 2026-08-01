## 1. Pack job (helm-ops + vfs encode)

- [x] 1.1 Add `JobRequest::Pack` + scan/plan + verb; fail unknown dest extensions before work
- [x] 1.2 Zip/tar/tar.gz pack encode helpers (temp → atomic publish on parent); cancel leaves dest untouched
- [x] 1.3 ConflictPolicy for existing dest (overwrite whole archive); unit tests
- [x] 1.4 Wire runner/journal progress for pack; tests for submit durability

## 2. file.pack + Alt+F5

- [x] 2.1 Register `file.pack` (`NameArgs`) in catalog + workspace handler (selection-or-cursor → other pane dest)
- [x] 2.2 Bind `Alt+F5` → `file.pack` in default keymap; update snapshots
- [x] 2.3 Core/CLI tests for `file.pack` dispatch

## 3. SevenZ read-only

- [ ] 3.1 Add `sevenz-rust`; extend `ArchiveKind` + sniffer for `.7z`
- [ ] 3.2 `SevenZArchiveProvider` list/read; mutations Unsupported; enter/mount wiring
- [ ] 3.3 Conformance + fixture tests; fuzz target + corpus; CI corpus replay includes 7z

## 4. Rar behind `unrar` feature

- [ ] 4.1 Add default-off `unrar` feature + optional provider; sniff/enter only when enabled
- [ ] 4.2 Tests: feature-off refuse; feature-on list/read fixture (cfg)
- [ ] 4.3 Docs note license/R5 + how to enable

## 5. Docs + product loop

- [ ] 5.1 Update `docs/running-helm.md`, `MVP-PLAN.md` slice (ii), `tech-stack.md` pins
- [ ] 5.2 Spine + `e2e.json` + script: pack zip → verify members; enter 7z → copy out
- [ ] 5.3 Green `forge e2e run` (wiring: pack job + 7z enter on product path)
