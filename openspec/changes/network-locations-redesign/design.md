## Context
Use design/workspace-refresh/network-prototype.html as the reference for each pane, including the picker, first visit, setup, shares, and management. Exclude its scenario controls and sample data.

## Goals / Non-Goals
Keep real platform sign-in, host trust, consent, keyboard access, exact mount selection and independent saved shortcuts. No transport changes.

## Decisions
Use both bounded catalogue windows without probing. Combine services for display by exact host only. Route actions through existing typed controllers and use the invoking pane for navigation. Keep interactive prompts in one focus trap.

## Risks / Trade-offs
Discovery is incomplete and cached. Preserve manual entry, errors, route history and stale or partial state. Do not equate presence with connectivity.
