## 1. Git readers

- [x] 1.1 Test and implement index and `HEAD` blob reads with the size cap, missing-in-HEAD (added) and missing-on-disk (deleted) cases.
- [x] 1.2 Test and implement paged `log --follow` parsing with renames, and windowed porcelain blame; prove cancellation with a fake runner and count launches during rapid cursor movement.

## 2. Core and API

- [ ] 2.1 Add the Quick View diff mode and the staged/unstaged choice; open the full diff from Git Changes rows.
- [ ] 2.2 Add history and blame commands and the history page query; update snapshots.

## 3. Frontends

- [ ] 3.1 Wire the diff mode, history list and blame in desktop, TUI and `helm-cli`.

## 4. Product loop

- [ ] 4.1 In a temp repo, edit a file, stage it, edit it again, and rename another file across two commits. Through `helm-cli workspace`, assert the staged and unstaged hunks differ correctly, an added file diffs against empty, the history of the renamed file lists both commits with both paths, and blame for lines 1–3 names the right commits. Disable Git and assert the commands are refused without running Git.
- [ ] 4.2 Update running-helm and the user guide.
