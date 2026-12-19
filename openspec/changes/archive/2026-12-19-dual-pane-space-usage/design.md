## Context

The API classifies the system drive separately. The scanner already supports local system disks. A single workspace slot currently forces unrelated scans to cancel each other.

## Goals / Non-Goals

Allow comparison of two local trees, keep subtree reuse and avoid extra work when idle. Remote scanning, persisted totals and new settings are out of scope.

## Decisions

Keep one retained root per pane. Both panes can read either tree. A shared scan follows the remaining visible Space usage view when the initiating pane moves on. Prefer the most specific covering root and give each listing a single writer. Watch events reach every covering tree. Clearing targets the visible scan or the active pane's own retained scan when outside a tree. The existing CLI wait uses one timeout across both scans.

## Risks / Trade-offs

Two concurrent scans can use twice the single-scan budget. The number of tabs cannot increase this bound. Cancel under each scan's existing apply guard before reattaching listings.
