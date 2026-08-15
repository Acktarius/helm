## Context

Drive capacity already enters Helm through native platform enumeration, travels as raw optional bytes on `Location`, and is exposed by `Query::Locations`. Desktop pane chrome separately asks core for a bounded `PaneChromeSnapshot`; core already resolves the pane's provider identity from the longest cached typed-location root that contains the current path. The desktop currently renders provider identity and breadcrumbs on one row, followed immediately by quick filter.

The pane must show capacity without squeezing long paths, adding render-time I/O, duplicating mount matching in TypeScript, or making the two listing headers drift vertically when only one pane has known data.

## Goals / Non-Goals

**Goals:**

- Carry one complete capacity pair for the mounted location serving a pane path.
- Keep mount selection and refresh policy in core while keeping human-readable formatting in the frontend.
- Present used/free space as quiet, glanceable context directly below the path.
- Keep both pane bodies aligned across known, unknown, local, and remote capacity states.
- Preserve keyboard-first behavior, bounded rendering, responsive layout, and useful screen-reader semantics.

**Non-Goals:**

- Polling, automatic capacity refresh, new platform probes, threshold warnings, quotas, or remote-provider capacity discovery.
- A new command or interactive capacity control.
- Adding the same strip to TUI pane chrome.

## Decisions

### Carry capacity as one optional pane-chrome object

`PaneChromeSnapshot` will gain an optional nested capacity value whose `total_bytes` and `available_bytes` members are both required when the object exists. This makes a partial pair unrepresentable on the wire and keeps the additive field absent for providers or paths without known capacity. Two independent optional fields were rejected because they create invalid states that every consumer must repair.

### Resolve identity and capacity from one cached longest-prefix match

Core will select the typed `Location` whose segment-aware root is the longest prefix of the pane's real path. That single match supplies provider refinement, label, and capacity. Pane chrome continues to use the cached locations snapshot and never requests a refresh, preserving the existing explicit refresh lifecycle and preventing path renders from becoming disk calls. Frontend matching against `Query::Locations` was rejected because it duplicates VPath and mount semantics outside core and creates a second asynchronous source for one row.

### Use a dedicated fixed-height strip below breadcrumbs

Each desktop pane will always render one capacity strip between its breadcrumb row and quick filter. Known data shows a slim used-space meter followed by used/free copy; unavailable data shows muted `Space unavailable` in the same footprint. This preserves cross-pane row alignment and gives breadcrumbs their full width. Appending the data to breadcrumbs was rejected because long paths would compete with capacity. A bottom status line was rejected because it separates the number from the drive and path it describes.

### Adapt copy before removing the meter

At ordinary widths the visible copy is `<used> used · <available> free`. At the existing narrow-pane container threshold the used phrase is hidden and `<available> free` remains beside the meter. The meter stays visually bounded between zero and full; when total is zero there is known text but no determinate fill. If available exceeds total, presentation clamps used bytes to zero. The accessible meter label includes used, free, and total values, and capacity is not announced as a live update.

### Accent only the active pane

The keyboard-active pane uses the existing accent fill, while the inactive pane uses the existing neutral strong-border color. Both use the established sunken track, extra-small type, secondary text, and tabular numerals. No new color token, motion, card, or control is introduced.

## Risks / Trade-offs

- **[Cached values may be stale until the existing locations refresh runs]** → Keep this visible state consistent with the location picker and avoid hidden probing; a future refresh policy can update both surfaces together.
- **[A permanent strip costs a small amount of vertical space]** → Keep it to one compact fixed-height row; stable left/right alignment is more useful than reclaiming the row only for unknown providers.
- **[Long localized numbers can crowd a very narrow pane]** → Use the existing container threshold to remove redundant used copy while retaining free space and the bounded meter.
- **[Shared API addition affects exhaustive fixtures]** → Keep it additive and optional, regenerate the schema client, and compile/test all current consumers.

## Migration Plan

Land the additive API and core mapping first, then update generated types and all shared-shape consumers, then render the desktop strip. Rollback removes the optional field and strip without changing stored data or commands.

## Open Questions

None. The approved design fixes placement, responsive behavior, unavailable and zero states, emphasis, and refresh ownership.
