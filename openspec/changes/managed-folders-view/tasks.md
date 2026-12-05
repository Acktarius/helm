## 1. Core and API

- [x] 1.1 Add windowed report paging and register `managed.*` commands; update snapshots.

## 2. Frontends

- [x] 2.1 Desktop view with groups, open, pin, plan and confirm-apply.
- [x] 2.1a Desktop Settings section with an empty state, guided add-location flow with location-specific retention and preview, tool switches, inline validation with fixes, reset per value, a source label for each value that has a supplying file, and search entries. Review against every rule in `docs/settings-ux.md`.
- [x] 2.2 TUI view and Settings section with the same actions and flow.

## 3. Product loop

- [ ] 3.0 Playwright: starting with no configuration, add a location with the guided flow using only the keyboard, see the preview, save, find the setting through Settings search, enter an overlapping folder and see the fix message.
- [ ] 3.1 Playwright: open the view on a fixture root, open a folder in the pane, pin one, apply a plan and undo it from Operations.
- [ ] 3.2 TUI PTY loop with the same steps.
- [ ] 3.3 Update the user guide.
