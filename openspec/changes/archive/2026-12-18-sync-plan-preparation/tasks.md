## 1. Preparation

- [x] 1.1 Reproduce missing feedback and pending review loss.
- [x] 1.2 Report proposed counts and verification progress through bounded windows.
- [x] 1.3 Display progress, preserve pending review while browsing, and document the behavior.

## 2. Verification

- [x] 2.1 Verify schema, core, client, and cancellation behavior.
- [x] 2.2 Verify the product loop and record the result.

## Product loop

The prior Windows release lost the requested review after selecting a row and changing filters while preparing. The rebuilt release showed live progress, allowed Stop and retry, and opened the full review after the same navigation on 3,002 proposed copies in isolated WebView2 fixtures. Both directories retained their original listings. CLI integration tests verified reviewed copies, skipped files, and rejection of stale plans. The terminal palette test verified review and approval.
