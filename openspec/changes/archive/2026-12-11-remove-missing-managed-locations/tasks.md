## 1. Remove missing locations

- [x] 1.1 Preview and revalidate mapped paths in core, with CLI and API coverage.
- [x] 1.2 Add the desktop button, review, cancel and result states.
- [x] 1.3 Verify the product loop and update the guides.

## Verification

The Windows release passed the WebView2 journey with an isolated profile. Cancellation preserved both missing locations. Confirmation restored the exact prior effective configuration, verified through the CLI, and left the original files intact. Core tests covered a folder returning before confirmation and unmapped and session roots. The CLI integration test covered an unavailable parent.
