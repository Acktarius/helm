## 1. Operation dialogs

- [x] 1.1 Test output previews, keyboard behavior and optional controls.
- [x] 1.2 Share native modal layout, typography, focus and actions across file operations.
- [x] 1.3 Show source and destination context and reveal archive options on demand.

## 2. Verification

- [x] 2.1 Run focused tests and build the desktop executable.
- [x] 2.2 Exercise the packaged WebView using isolated files and record the result.

## Verification

The Windows release passed 213 focused frontend tests and the required theme and layout checks. The Windows WebView test used isolated settings and disposable files. It compared the new ZIP member with the original file, verified that a conflicting archive was unchanged, checked a junction's resolved target, and created a file and a folder. Enter on Cancel created nothing. Escape from Files → Pack returned the next arrow to the list. Right Alt filtering moved the cursor on the first Down and Up.

At 900 × 480, Copy, Move, Delete, Unpack and encrypted Pack kept pane geometry stable. The password fields were keyboard reachable without horizontal overflow. The desktop uses existing core operations and the same CLI and terminal contracts.
