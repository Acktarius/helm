/**
 * How many rows each pane's scroller currently shows — the page size
 * `cursor.page_up`/`cursor.page_down` need, which only the renderer knows
 * (core's `PageArgs`: a bare chord dispatch defaults `rows` to 1, i.e.
 * "PgUp moves one row").
 *
 * A tiny registry rather than a signal: the value is read at most once per
 * keypress, by the chord resolver, which lives outside any component. The
 * `FilePanel` owning each pane registers its own measurer and unregisters
 * on cleanup, so a remounted panel never leaves a stale reader behind.
 */
import type { PaneSide } from "../generated/api";

const measurers = new Map<PaneSide, () => number>();
const pageScrollers = new Map<PaneSide, (rows: number, direction: 1 | -1) => void>();

/** Register `measure` as `side`'s page-size source; returns the unregister. */
export function registerPageRows(side: PaneSide, measure: () => number): () => void {
  measurers.set(side, measure);
  return () => {
    measurers.delete(side);
  };
}

/** `side`'s current page size in rows, or `undefined` before its panel mounts. */
export function pageRows(side: PaneSide): number | undefined {
  return measurers.get(side)?.();
}

/**
 * Register how `side` applies a page step to its own scroller.
 *
 * Paging must move the VIEWPORT by the same amount core moves the cursor
 * (Total Commander keeps the selection's screen line); only the panel owns
 * its scroller element, so it registers the applier and the shell invokes
 * it after a page command executes.
 */
export function registerPageScroller(
  side: PaneSide,
  scroll: (rows: number, direction: 1 | -1) => void,
): () => void {
  pageScrollers.set(side, scroll);
  return () => {
    pageScrollers.delete(side);
  };
}

/** Apply a full-page viewport step on `side`; `false` when unregistered. */
export function scrollPageViewport(side: PaneSide, rows: number, direction: 1 | -1): boolean {
  const scroll = pageScrollers.get(side);
  if (scroll == null || !Number.isFinite(rows) || rows <= 0) {
    return false;
  }
  scroll(Math.floor(rows), direction);
  return true;
}

/**
 * Is `id` a command whose page size is the renderer's to supply?
 *
 * The set lives here, not in `keys/`: the key layer is guarded (by
 * `keys/chord.test.ts`) against naming command namespaces, because a
 * frontend that names commands is deciding what a key means. This is the
 * opposite direction of knowledge — core resolved the command; the panel
 * only recognizes the two ids whose `PageArgs.rows` it must measure for.
 */
export function isPageCommand(id: string): boolean {
  return id === "cursor.page_up" || id === "cursor.page_down";
}

/** The pane addressed by an outcome, falling back for commands without pane args. */
export function executedPaneSide(pane: PaneSide | undefined, activeSide: PaneSide): PaneSide {
  return pane ?? activeSide;
}

interface WorkspaceRefreshTargets {
  active_side: PaneSide;
  left: { active_tab: number };
  right: { active_tab: number };
}

/** Active tab in the pane addressed by a completed command. */
export function executedPaneTab(
  workspace: WorkspaceRefreshTargets,
  pane: PaneSide | undefined,
): number {
  const side = executedPaneSide(pane, workspace.active_side);
  return side === "left" ? workspace.left.active_tab : workspace.right.active_tab;
}

/** Route a completed page command to the pane and row count it actually addressed. */
export function scrollExecutedPageViewport(
  id: string,
  pane: PaneSide | undefined,
  activeSide: PaneSide,
  executedRows?: number,
): boolean {
  if (!isPageCommand(id)) return false;
  const side = executedPaneSide(pane, activeSide);
  const rows = executedRows ?? pageRows(side);
  if (rows === undefined) return false;
  return scrollPageViewport(side, rows, id === "cursor.page_down" ? 1 : -1);
}
