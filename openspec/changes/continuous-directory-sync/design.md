## Decisions

Retain cancellable Rust scans and the path, depth and explicit entry safeguards. Merge the two ordered trees without copying their keys into a third tree. Record visible, different and issue indices once during classification. Keep review and digest independent of display filters. Memory in the core still scales with observed entries.

Extend SyncWindow with a defaulted display filter and return full counts plus the selected extent. Existing requests mean All. Rebuild Rust clients and regenerate desktop types together. The terminal and CLI reuse these indices.

Give the desktop a bounded overscanned window and fixed row geometry. Keep expanded details outside the row stream. Map large logical ranges onto a bounded physical scrollbar so the last file remains accessible. Keep diff navigation separate.

## Risks

Reject obsolete reads after navigation, session changes or actions. Preserve a reviewed plan on scroll alone. Treat incomplete scans as read-only.
