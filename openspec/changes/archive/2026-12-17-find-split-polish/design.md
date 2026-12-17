## Context

The approved reference is design/workspace-refresh/find-split-preview.html. Retain the three tabs, split pane, layout breakpoints and footer.

## Goals / Non-Goals

Keep keyboard access, distinguish filenames from paths and show matching text where available. No background indexing, new search engine or browser history store.

## Decisions

Use the existing recent search controller and explicit history button. Keep recording opt-in. Capture up to 192 source bytes around the first positive match in the existing scan buffer. Return the optional excerpt only in refined result windows, outside legacy rows and saved criteria. Render only returned hits and use the submitted query for safe highlighting. Reuse sort, refine and preview. Resolve Auto in shared settings so desktop, TUI and CLI agree. Preserve explicit off even when written by older versions.

## Risks / Trade-offs

Index hits can omit fresh files. Keep source and folder retry visible. Verify keyboard navigation and clipping with long paths and content. Users can return to folder scans in Settings.
