## Context

The existing helper uses one symmetric safe band. That is correct for minimum-movement reveal but cannot keep a stable leading edge when cursor direction reverses or repeats.

## Goals / Non-Goals

**Goals:**

- Keep each same-listing Up/Down cursor projection at its directional four-row boundary.
- Preserve core cursor ownership, bounded virtual windows, manual scroll stability, and legal boundary behavior.

**Non-Goals:**

- Do not add keyboard-intent plumbing, input-mode state, animation, or change click/selection styling.

## Decisions

- Derive direction from consecutive core cursor indexes only while stable listing identity is unchanged. This survives skipped intermediate projections without duplicating cursor state.
- Keep the current minimum-movement calculation for initial and changed-listing projections, where no meaningful navigation direction exists.
- Calculate directional anchors in the pure windowing helper so short panes and listing bounds share one clamp policy.

## Risks / Trade-offs

- A same-listing pointer cursor move also has a direction and can anchor. This is acceptable because core remains authoritative and the behavior is limited to a cursor that actually moved; unchanged manual scroll remains untouched.
- Rapid async commands may skip intermediate projections. Using the sign rather than requiring a one-row delta keeps the landed cursor on the correct edge.
