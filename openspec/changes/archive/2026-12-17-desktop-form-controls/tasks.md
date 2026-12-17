## 1. Desktop forms

- [x] 1.1 Share field and dropdown styling across themes and compound fields.
- [x] 1.2 Verify keyboard focus and the Copy workflow in WebView2.

## Product loop

Windows WebView2 release verification passed. Keyboard traversal compared Find and Copy field styles, exercised the switch and speed dropdown, checked focus during validation, and verified the filtered copy on disk. A second run checked Copy in all three themes, native select fallback under emulated forced colors, Settings focus and single outlines in the command palette and Managed Folders. The CLI loop is not applicable because the change only styles desktop controls.

The focused desktop suite, contrast and text-fit gates passed. A broader run also reproduced a pre-existing split-file title mismatch in attributesSplitDialogs.dom.test.ts against the unchanged operationTitle function.
