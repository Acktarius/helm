## ADDED Requirements

### Requirement: The Favorites quick menu is a compact accessible menu
The desktop SHALL render the core quick-menu view as a menu anchored under the invoking toolbar chevron, or under the active pane's header when invoked by command or chord. It SHALL be clamped inside the viewport, between 16rem and 28rem wide, and scroll internally when taller than the available height.

Semantics: the menu SHALL use `role="menu"`. Each section SHALL be a `role="group"` named by its section title, with separators between sections. Rows SHALL be single-line menu items showing the label, a truncated secondary path, the slot digit (exposed as `aria-keyshortcuts`) and any live favorite chord. The full target SHALL be available as the accessible description and tooltip. The captured tab's current folder, if it is a displayed favorite, SHALL carry `aria-current`.

Keyboard: the menu SHALL support ArrowUp/ArrowDown with wrap, Home/End, and Enter/Space to activate. Digits 1–9 SHALL activate slotted favorites. Other printable characters SHALL move focus to the next item whose label starts with that character and SHALL never activate. Escape SHALL close the menu and restore focus to its invoker. Tab SHALL close it and continue normal focus order. A pointer press outside SHALL close it without activating anything behind it.

Activation: Enter or a click SHALL open the destination in the captured tab and focus that pane. The picker-scoped new-tab and other-pane bindings from 8b SHALL apply with the same semantics. More… SHALL open the full picker for the same captured pane with the All filter and an empty query.

Lifecycle: while the menu is open, workspace chords SHALL NOT execute. The menu SHALL NOT change under the pointer when a background update arrives. An activation whose favorite has disappeared SHALL show the typed error inline and keep the menu open.

States: an empty store SHALL show a disabled "No favorites yet" item and More…. An unavailable store SHALL show a disabled diagnostic item, the recents and More….

#### Scenario: Mouse user opens a favorite in two clicks
- **WHEN** the user clicks the Favorites chevron and then a favorite row
- **THEN** the captured pane navigates to that favorite, the menu closes and focus is in that pane

#### Scenario: Digit opens a slotted favorite beyond the cap
- **WHEN** the menu is open and the user presses 3, which is assigned to favorite 30
- **THEN** favorite 30 opens in the captured tab although its row was not displayed

#### Scenario: Letters only move focus
- **WHEN** the menu is open and the user presses `d`
- **THEN** focus moves to the next item whose label starts with `d` and nothing is activated

#### Scenario: More opens the picker for the same pane
- **WHEN** the menu was opened while the left pane was active and the user chooses More…
- **THEN** the full picker opens for the left pane with the All filter and an empty search

#### Scenario: Escape restores focus
- **WHEN** the menu was opened from the chevron and the user presses Escape
- **THEN** the menu closes, focus returns to the chevron and no workspace command ran

### Requirement: The favorites manager assigns a per-favorite keyboard shortcut
8b's favorites manager SHALL offer a Keyboard shortcut field for each saved favorite. The field is separate from the Quick key slot, and the manager SHALL explain the difference: a quick key works inside the Favorites menus and picker, while a shortcut works anywhere in the workspace.

Capturing a chord SHALL follow the Settings keymap capture rule: one chord, and Escape disarms. The captured chord SHALL show core's binding preview and require explicit confirmation when it displaces a binding or warns. Confirming SHALL dispatch the rebind with the favorite's ID; Remove shortcut SHALL reset that chord.

The shortcut SHALL persist immediately and independently of the favorite's Save/Cancel draft, and SHALL be disabled for a favorite that has not yet been saved. Keymap write failures SHALL be shown on the field without discarding the favorite draft.

When a favorite that has bound chords is removed, the removal feedback SHALL name those chords and state that they will not work until the removal is undone or the chords are reassigned.

#### Scenario: Assigning a shortcut with a displacement
- **WHEN** the user captures `Ctrl+F` for favorite `Helm` in the manager
- **THEN** the field shows that quick filter would be displaced in desktop and terminal keymaps and writes nothing until the user confirms

#### Scenario: Shortcut and draft are independent
- **WHEN** a favorite has an unsaved label edit and the user assigns a shortcut, then cancels the draft
- **THEN** the shortcut remains bound to the favorite's ID and the label edit is discarded

#### Scenario: Removal names the affected chord
- **WHEN** a favorite with `Alt+Shift+H` is removed
- **THEN** the removal feedback names `Alt+Shift+H` alongside Undo
