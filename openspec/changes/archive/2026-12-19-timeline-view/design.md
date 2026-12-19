## Context

The folder listing owns sorting, identity and selection. Its consumers request a window of entries with stable row heights.

## Goals / Non-Goals

Show time groups without adding selectable headings or changing the user's preferred sort. Leave general grouping, collapsing groups and automatic rules for later.

## Decisions

Use the existing directory-first modification sort as a temporary overlay. Compute calendar groups for returned rows from existing metadata. The parent stays first. A date rail marks the start of each group and repeats the current label at the visible edge. Use local dates and Monday-based weeks, with day groups taking precedence over weeks and weeks over months.

## Risks / Trade-offs

Files with missing timestamps follow the existing modification sort and get an explicit label. Both the cursor and marked entries keep their identities. An explicit sort returns to Details.
