## 1. Session deadlines + non-blocking open

- [x] 1.1 Listing deadline policy type + defaults (slow / first-batch / hard); inject Clock into open path
- [x] 1.2 Move initial `provider.list` onto worker so `open` returns promptly; hang → session Failed
- [x] 1.3 Worker: emit/mark Slow after threshold; first-batch timeout; hard abort keeps partial rows
- [x] 1.4 Tests with FakeVfs delay/hang + TestClock (query_window non-blocking)

## 2. API observability + faults

- [x] 2.1 Expose enumeration phase/failure on API queries/events; update snapshots
- [x] 2.2 Extend FakeVfs list delay/hang if missing; fault-injection tests
- [x] 2.3 Docs: running-helm + MVP-PLAN Tier 1 budget follow-up status

## 3. Product loop

- [x] 3.1 Spine + e2e: hung list fixture → open returns; slow/timeout observable; query_window ok
- [x] 3.2 Green `forge e2e run`
