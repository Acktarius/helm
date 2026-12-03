## Implementation and verification

- [x] 1. Persist the terminal preference and resolve it for F9 and command handoff.
- [x] 2. Add the preference to Tools and CLI settings and document Windows behavior.
- [x] 3. Verify automatic and custom terminal launches, settings persistence, and the desktop release.

The Windows desktop release was driven through both the F9 button and the keyboard shortcut with distinct folders in the two panes. All seven launches reported the selected pane's folder inside the child process, including launches with a configured executable whose path contained spaces.
