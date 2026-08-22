## Context

The panel already has the right ownership and performance boundaries: core reports the cursor, the frontend fetches bounded windows with overscan, and same-cursor refreshes preserve manual scrolling. The defect is isolated to a recent directional rule that forces every changed cursor projection onto one of two four-row anchors. On reversal, that rule can move the viewport opposite to the cursor and make the active row jump across the pane.

## Goals / Non-Goals

**Goals:**

- Make ordinary Arrow navigation move the active row naturally through a stable viewport.
- Keep one full context row at the leading edge once viewport following begins.
- Make one-row cursor movement produce at most one-row viewport movement and no opposite-direction movement.
- Preserve manual scrolling and bounded window transfers.

**Non-Goals:**

- Do not animate programmatic scrolling.
- Do not add local cursor or input-mode state.
- Do not change core commands, row styling, paging size, or pointer selection behavior.

## Decisions

- Replace direction-aware anchoring with a symmetric one-row safe region. Minimum movement is easier to predict and makes reversal free of viewport movement while the row remains in view.
- Keep cursor projection identity only as a reveal/no-reveal decision. It still prevents same-cursor bounded refreshes from undoing manual scroll, but it no longer reports movement direction.
- Keep programmatic keyboard following immediate. Smooth-scroll animation can trail rapid key input or queue intermediate targets; stable one-row geometry is the intended smoothness.
- Keep the existing guarded fetch after a real scroll change. Overscan remains responsible for avoiding an IPC query on each keypress.

## Risks / Trade-offs

- [Risk] Reducing the margin from four rows to one shows less look-ahead context. → This is deliberate: the user chose natural file-manager movement over a fixed directional anchor, while one row still avoids pinning the cursor directly to the viewport edge.
- [Risk] Fractional viewport and row geometry can produce sub-pixel values. → Keep the current pixel arithmetic and assert with a row-relative tolerance in WebKit.
- [Risk] A changed listing can reuse the same numeric cursor index. → Preserve the existing full listing-identity comparison so the new listing still gets a minimum-movement reveal.
