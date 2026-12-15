## 1. Measurement and provider

- [x] 1.1 Prototype `ls-tree` plus `cat-file --batch` and measure listing and read time on a large Windows repository; write the ADR.
- [x] 1.2 Test and implement the read-only provider: listing, metadata with object IDs, streaming reads, refused writes, submodules, LFS pointers, missing objects, process cleanup.

## 2. Routes and compare

- [x] 2.1 Add the revision route with name resolution to a fixed commit and session restore; open at the same relative folder or the root.
- [x] 2.2 Add optional content identity to listing entries and the same-source comparison in Directory Compare; keep the no-read guarantee.

## 3. API and frontends

- [x] 3.1 Add the command, route kind and fields; update snapshots.
- [ ] 3.2 Revision picker and header in desktop and TUI; `helm-cli` support.

## 4. Product loop

- [ ] 4.1 In a temp repo with two tagged commits where one file changed, one was added and one is unchanged, open `v1` and `v2` in the two panes through `helm-cli workspace` and assert Directory Compare marks only the changed and unique files. Copy a file out of `v1` to a scratch folder and assert its bytes. Assert writes into the revision pane are refused. Move the branch and assert an open branch route still shows the original commit.
- [ ] 4.2 Update running-helm and the user guide.
