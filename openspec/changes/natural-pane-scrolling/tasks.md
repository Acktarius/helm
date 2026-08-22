## 1. Natural scroll model

- [x] 1.1 Add failing projection and window-arithmetic regressions for stable in-region movement, one-row edge following, reversal without viewport motion, changed listings, bounds, and short panes; then remove directional tracking and implement the one-row minimum-movement rule.
- [x] 1.2 Update the `FilePanel` runtime caller and focused source/wiring guards to use reveal-only projection decisions while preserving same-cursor manual scrolling and bounded overscan fetches.

## 2. Product proof and verification

- [ ] 2.1 Replace the directional-anchor real Tauri/WebKit assertions with rapid Down/Up burst and reversal geometry checks that reject opposite-direction or multi-row viewport jumps and prove the one-row safe edge.
- [ ] 2.2 Run the focused frontend regressions, affected frontend suite, typecheck/build, row-motion check, and the release-shaped real-desktop product loop; record passing evidence.
