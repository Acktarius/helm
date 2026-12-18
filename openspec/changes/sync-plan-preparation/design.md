## Context

The comparison can be metadata-only. The plan binds file contents and identity before approval, so checking every proposed action is a separate, potentially longer operation.

## Goals / Non-Goals

Show meaningful feedback without weakening evidence checks or sending the full plan to a frontend. Leave execution and approval rules unchanged.

## Decisions

Count actions as the worker builds the ordered plan. Publish counts and the checked position through existing window polling. Keep the receipt private until all checks succeed. Distinguish a pending review from a displayed approval when navigating the comparison.

## Risks / Trade-offs

Action counts measure work items and cannot predict duration. A large file or a blocked provider can hold the counter steady. Keep Stop available and withhold approval on cancellation or failure.
