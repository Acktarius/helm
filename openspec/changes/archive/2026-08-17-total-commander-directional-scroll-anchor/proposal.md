## Why

The current symmetric cursor safe band lets the active row drift across the pane after reversing direction and during repeated Arrow input. Total Commander keeps the cursor at the leading four-row boundary once scrolling is active, so Up remains near the top and Down remains near the bottom.

## What Changes

- Make the four-row cursor margin directional for consecutive core cursor moves in one listing.
- Keep every landed Up projection at the top four-row boundary and every landed Down projection at the bottom four-row boundary when listing bounds allow.
- Preserve neutral minimum-movement reveal for initial or changed listings and preserve manual scrolling when the cursor has not moved.
- Add focused sequence tests and a real-WebKit rapid-input/reversal regression using live row rectangles.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `file-panel`: Replace the symmetric safe-band rule with stable directional cursor anchoring for repeated and reversed navigation.

## Impact

The change is limited to the desktop file-panel cursor projection decision, scroll arithmetic, existing caller, tests, and the file-panel specification. It changes no API, keymap, dependency, core cursor ownership, or row styling. The design is direct and has no high-risk surface; the proposal and focused spec capture the decision without a separate long-form design record.

No ADR — non-architectural change
