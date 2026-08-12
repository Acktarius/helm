## ADDED Requirements

### Requirement: Real WebKit proves the file context menu
The real-webview Playwright suite SHALL right-click a non-cursor fixture row and prove
that the resulting menu is live-registry projected, accessible, viewport-contained, and
targets that row through observable product effects. It SHALL also cover Shift+F10,
keyboard traversal, Escape focus restoration, a routed overlay action, and a
prompt-backed file action without direct core or bridge access.

#### Scenario: Right-click View targets the chosen row
- **WHEN** Playwright right-clicks a non-cursor file row and activates View
- **THEN** the viewer opens for that row and the menu is closed

#### Scenario: Prompt-backed action changes the fixture
- **WHEN** Playwright reopens the menu, chooses a prompt-backed file action, and confirms it
- **THEN** the file listing shows the resulting domain change

#### Scenario: Keyboard path restores list focus
- **WHEN** Playwright opens the menu with Shift+F10, traverses actions, and presses Escape
- **THEN** the popup closes and actual WebKit focus returns to the originating file list
