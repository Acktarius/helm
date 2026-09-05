import type { FileSource, PaneSide } from "../generated/api";
import type { Point } from "./contextMenuGeometry";

export interface ContextMenuIntent {
  source?: FileSource;
  side: PaneSide;
  tab: number;
  index: number;
  anchor: Point;
  origin: HTMLElement;
}

interface ContextMenuOpenDependencies {
  placeCursor: (side: PaneSide, index: number) => Promise<boolean>;
  isCurrent: (identity: Pick<ContextMenuIntent, "side" | "tab">) => boolean;
  publishOpen: (intent: ContextMenuIntent) => void;
}

interface ContextMenuActivationDependencies {
  close: () => void;
  isCurrent: (identity: Pick<ContextMenuIntent, "side" | "tab">) => boolean;
  route: (id: string) => Promise<unknown>;
}

/** Close first, then dispatch only while the menu's pane/tab identity is live. */
export async function activateContextMenuCommand(
  intent: ContextMenuIntent,
  id: string,
  dependencies: ContextMenuActivationDependencies,
): Promise<boolean> {
  dependencies.close();
  if (!dependencies.isCurrent(intent)) return false;
  await dependencies.route(id);
  return true;
}

/** Keep core cursor placement ahead of the shell-owned popup signal. */
export async function openContextMenuAfterCursorPlacement(
  intent: ContextMenuIntent,
  dependencies: ContextMenuOpenDependencies,
): Promise<boolean> {
  if (!(await dependencies.placeCursor(intent.side, intent.index))) return false;
  if (!dependencies.isCurrent(intent)) return false;
  dependencies.publishOpen(intent);
  return true;
}

interface KeyboardContextMenuTarget {
  source?: FileSource;
  side: PaneSide;
  tab: number;
  windowOffset: number;
  renderedRowCount: number;
  cursorIndex: number | null | undefined;
  origin: HTMLElement;
  rowForIndex: (index: number) => HTMLElement | null;
}

/** Build a keyboard-open intent only from the bounded window's core cursor. */
export function deriveKeyboardContextMenuIntent(
  target: KeyboardContextMenuTarget,
): ContextMenuIntent | null {
  const { cursorIndex } = target;
  if (
    cursorIndex == null ||
    cursorIndex < target.windowOffset ||
    cursorIndex >= target.windowOffset + target.renderedRowCount
  ) {
    return null;
  }
  const row = target.rowForIndex(cursorIndex);
  if (row == null) return null;
  const bounds = row.getBoundingClientRect();
  return {
    ...(target.source === undefined ? {} : {source: {...target.source, fallback_index: cursorIndex}}),
    side: target.side,
    tab: target.tab,
    index: cursorIndex,
    anchor: { x: bounds.left, y: bounds.bottom },
    origin: target.origin,
  };
}
