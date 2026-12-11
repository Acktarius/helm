## 1. Desktop settings

- [x] 1.1 Show compact locations, filtering and optional advanced tabs with search navigation.
- [x] 1.2 Preview the default folder directly and retain custom types, keep times and tool wiring.
- [x] 1.3 Update guides and test both paths.
- [x] 1.4 Verify the Windows desktop journey.

## Verification

Windows WebView2 passed quick and custom setup, CLI readback, search, filtering, preview, cleanup and undo from the pane. The drawer Undo button also restored the files. Ctrl+Z with focus still in the drawer after closing Details did not restore files in a separate check. That shortcut issue is deferred.
