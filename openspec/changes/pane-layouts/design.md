## Context

The virtualized grid already supports bounded windows and keyboard steps. The existing usage scan publishes percentages and progress.

## Goals / Non-Goals

Keep the cursor, marks and sort across switches. Avoid per-file work on navigation. No new scan engine, persisted folder database or image formats.

## Decisions

Report the effective layout with the bounded window and workspace. Compact and Tiles use row-major grids. Space usage reuses covered results or explicitly starts the local scan. Leaving coverage returns to Details. No automatic scan. Match folder names without opening files. A manual selection overrides automatic matching for this visit.

## Risks / Trade-offs

Names are predictable but cannot identify every collection. Default to off. Reject unsupported scans before changing the layout. The terminal stays in its single-column layout.
