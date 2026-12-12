## Context

Argument forms currently participate in workspace layout. Transfers and delete confirmations already use native modal dialogs.

## Goals / Non-Goals

Preserve pane geometry, focus and command semantics. Keep running jobs visible in the activity area. Avoid new dependencies and filesystem logic in the webview.

## Decisions

Use the native dialog top layer for keyboard and pointer isolation. Share heading, path, input and footer styles using the current theme tokens. Give short forms a narrower measure. Use bounded pane data for contextual hints and keep core responsible for conflict decisions.

## Risks / Trade-offs

Small windows require scrolling, particularly with encryption enabled. Keep actions reachable and allow paths to wrap. A window of rows can only give positive collision hints, never guarantee a free name.
