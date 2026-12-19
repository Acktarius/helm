## Context
Core delivers bounded windows. Virtualized file rows, commands and selection share one entry index.

## Goals / Non-Goals
Keep this index independent of headers and avoid directory reads or recursive size scans. No persistent preference or automatic layout change.

## Decisions
Group filtered, newest-first entry IDs in Rust. Cache the projection until membership or metadata changes. Keep the parent outside sections. Return section summaries even when folded. Bound extension metadata by combining excess suffixes under Other extensions. Use local Timeline cutoffs. Desktop converts between entry and visual positions for rendering and scrolling. Folding is local to the current folder layout.

## Risks / Trade-offs
Extra ID storage while grouping avoids scanning the listing on each scroll. Test filters, changes, cursor identity, marks and small windows.
