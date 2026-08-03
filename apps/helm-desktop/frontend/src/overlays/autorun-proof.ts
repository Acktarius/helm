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
