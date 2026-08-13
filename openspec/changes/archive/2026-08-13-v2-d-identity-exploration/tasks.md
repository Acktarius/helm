## 1. Generator foundation

- [x] 1.1 Create `design/identity/` with a `build.mjs` generator seeded from
      `design/signature-theme/build.mjs`, upgraded to render the current V2-b
      shell chrome (tabs, breadcrumb path bar, location strip, column headers,
      quick-filter bar, rows, fn-bar, status bar, queue strip) from a
      per-candidate data object; verify against the shipped `tokens.css` role
      names and row/icon dimensions
- [x] 1.2 Add `check-candidates.mjs` adapting the OKLCH → WCAG contrast math and
      thresholds from `apps/helm-desktop/frontend/scripts/check-contrast.mjs` to
      candidate token maps (dark + light); wire it into `build.mjs` so a failing
      candidate blocks with candidate/variant/role-pair/ratio output
- [x] 1.3 Copy the compared icon assets into `design/identity/icons/{lucide,phosphor,tabler,hand-drawn}/`
      covering every glyph role the app uses today (directory, file, symlink,
      seven providers, warning, close, empty states); record each set's license
      and source in `design/identity/README.md`

## 2. Candidates

- [x] 2.1 Author candidate A "Night Helm evolved": full role-token map (dark +
      light), density values, motion parameters; build passes contrast
- [x] 2.2 Author candidate B "Signal evolved" (near-black + loud teal built out to
      a full identity): full token map (dark + light), density, motion; build
      passes contrast
- [x] 2.3 Author candidate C, a new direction (not navy, not near-black-teal):
      full token map (dark + light), density, motion; build passes contrast
- [x] 2.4 Emit per-candidate pages: main shell, density triptych
      (compact/default/comfortable row grids), motion demo (chrome-entrance,
      overlay open/close, hover/focus — 80/160/200 ms tokens only, zero row
      motion, reduced-motion note)

## 3. Comparison surfaces

- [x] 3.1 Build the icon comparison page: same shell region (rows, fn-bar,
      provider chips) in Lucide vs. Phosphor vs. Tabler vs. hybrid at exact real
      sizes (14 px rows, 16 px chrome), viewable in each candidate's palette
- [x] 3.2 Build `index.html` picker presenting all three candidates side by side
      with links to every per-candidate page and the icon comparison

## 4. Pick and record

- [x] 4.1 Present the picker to the user; run at most one revision round on the
      viewed candidates (R7 timebox)
- [x] 4.2 Write `design/identity/DECISION.md`: winning identity, icon-set
      decision, rationale for both, and the R9 hardware plan (hardware to acquire
      + what the beta-tester matrix must cover, purchase trigger tied to V2-c
      completion)
- [x] 4.3 Confirm no production paths changed (`git diff --stat` touches only
      `design/identity/` and `openspec/`); note in DECISION.md that
      `v2-d-implement-identity` is blocked on this record plus V2-c completion
