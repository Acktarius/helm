import type { LocationInfo, WorkspaceSnapshot } from "../generated/api";
import type { ExecutedPane } from "../keys/resolver";

/**
 * Did `HELM_UI_AUTORUN=overlays` actually land a domain side effect?
 *
 * The autorun opens the palette via `palette.open`, then executes
 * `hotlist.add` the same way a palette confirm would, and re-queries
 * `Query::Hotlist`. `afterCount > beforeCount` is the whole rule — a
 * dialog that only opened, or an execute that never landed, leaves the
 * counts equal and must read as failure. Opening the overlay alone must
 * never pass.
 */
export function overlaysAutorunSucceeded(
  beforeCount: number,
  afterCount: number,
): boolean {
  return afterCount > beforeCount;
}

/**
 * Active tab path for a pane column — same field the locations autorun
 * asserts against after `locations.open`.
 */
export function activePanePath(
  workspace: WorkspaceSnapshot,
  pane: ExecutedPane,
): string | null {
  const column = pane === "left" ? workspace.left : workspace.right;
  const tab = column.tabs.find((t) => t.tab === column.active_tab);
  return tab?.path ?? null;
}

/**
 * Pick a location whose root is not the pane's current path — so a
 * successful `locations.open` must change the path. Prefer the first
 * differing entry (typically system `/` when the shell opened on a
 * subdirectory).
 */
export function pickLocationDifferingFrom(
  locations: LocationInfo[],
  currentPath: string,
): LocationInfo | null {
  return locations.find((loc) => loc.root !== currentPath) ?? null;
}

/**
 * Did `HELM_UI_AUTORUN=locations-menu` actually navigate the target pane?
 *
 * Success requires the post-open path to equal the chosen location root
 * *and* differ from the path before the pick. Opening the overlay alone
 * (or skipping `locations.open`) leaves `afterPath === beforePath` and
 * must fail — never stub success from dialog-open.
 */
export function locationsAutorunSucceeded(
  beforePath: string,
  afterPath: string,
  chosenRoot: string,
): boolean {
  return afterPath === chosenRoot && afterPath !== beforePath;
}
