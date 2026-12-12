# Design

The scheduler owns waiting order. The desktop supplies two job identifiers, never a sorted copy of the queue. Under the jobs lock, validate both records, rank live waiters and select the next worker by rank and submission ID. Active pages use that same order. No permanent priority is written to the journal. Bulk pause holds waiting jobs before running workers can release slots. Workers pause at safe boundaries. Resume only touches paused work.

Use the existing reveal and retry commands. Only observations with a known split support file outcome counts. Graph samples are taken from observed byte rates and bounded to the last minute of the open dialog. No raw file stream or new timer crosses the bridge.
