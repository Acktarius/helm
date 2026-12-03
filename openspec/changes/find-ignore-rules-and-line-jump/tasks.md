## 1. Ignore criterion

- [ ] 1.1 Test and implement the batched Git ignore query in `helm-vcs` with a fake runner: nested rules, negation, tracked-but-matching files, cancellation.
- [ ] 1.2 Add the criterion, pruning before listing, and coverage reasons for skipped, unavailable and non-worktree roots; count listing calls to prove pruning.

## 2. Line positions and editor

- [ ] 2.1 Record first-match line and column on content hits, including matches spanning chunks.
- [ ] 2.2 Open hits in the viewer at the line; add the editor line-argument setting and launcher support with argv expansion tests.

## 3. API and frontends

- [ ] 3.1 Add additive API fields and update snapshots.
- [ ] 3.2 Expose the criterion and line column in desktop and TUI Find, and `--skip-ignored` in `helm-cli find`.

## 4. Product loop

- [ ] 4.1 In a temp Git repo with `.gitignore` ignoring `target/` and `*.log`, a negated `!keep.log`, a tracked file matching an ignore pattern and a needle in each, run `helm-cli find` with and without `--skip-ignored`. Assert the hit sets, coverage counts, and that `target/` is never listed. Assert the reported line and column of a hit and that opening it in the viewer lands on that line.
- [ ] 4.2 Update the settings example, running-helm and user guide.
