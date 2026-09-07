/**
 * Pure model for the redesigned eight-action shortcut bar
 * (workspace-shell-redesign, desktop-discoverability spec: "Function-key bar
 * is a live, hideable, active-pane surface").
 *
 * `find.start` moves to the toolbar under this redesign, so the roster drops
 * from today's nine ids (`fnbar/fnBar.ts` `FN_BAR_COMMAND_IDS`) to eight. The
 * visible compact title comes from the typed `SHORTCUT_COMPACT_TITLES` map
 * below, keyed by command id; the full accessible title and key-cap must
 * come only from the live `Query::Commands` registry passed in, so a
 * rebound keymap moves the cap with no code change.
 *
 * NOT YET IMPLEMENTED — group-1 red half of the red/green cycle. The
 * `shortcutRosterButtons` throw and the `trashKeyCap` throw exist only so the
 * test file compiles against a real shape; the real projection (and its
 * integration into `FunctionKeyBar.tsx`) lands in group 2 (tasks.md 2.3).
 */
import type { CommandInfo } from "../generated/api";

/** Target eight-id roster (desktop-discoverability spec) — find.start relocates to the toolbar. */
export const SHORTCUT_ROSTER_COMMAND_IDS = [
  "view.open",
  "file.edit",
  "file.copy",
  "file.move",
  "file.mkdir",
  "file.trash",
  "shell.open_terminal",
  "palette.open",
] as const;

export type ShortcutRosterCommandId = (typeof SHORTCUT_ROSTER_COMMAND_IDS)[number];

/** Typed compact presentation titles, keyed by command id (desktop-discoverability spec). */
export const SHORTCUT_COMPACT_TITLES: Record<ShortcutRosterCommandId, string> = {
  "view.open": "View",
  "file.edit": "Edit",
  "file.copy": "Copy",
  "file.move": "Move",
  "file.mkdir": "New folder",
  "file.trash": "Delete",
  "shell.open_terminal": "Terminal",
  "palette.open": "Commands",
};

export interface ShortcutButton {
  id: string;
  /** Short label from SHORTCUT_COMPACT_TITLES — never the live registry title. */
  compactTitle: string;
  /** Full live registry title, for the accessible name / tooltip. */
  fullTitle: string;
  /** Live key-cap from the current keymap; "" when unbound. */
  keyCap: string;
}

/**
 * Preferred key-cap for `file.trash`: "Delete" when it is one of the actual
 * live bindings, otherwise another real binding, otherwise "" — never a
 * painted key that disagrees with the live keymap.
 */
export function trashKeyCap(_commands: readonly CommandInfo[]): string {
  throw new Error("trash Delete-alias selection is not implemented yet (group 2)");
}

/** Project the eight-id roster: compact title from the typed map, rest from the live registry. */
export function shortcutRosterButtons(
  _commands: readonly CommandInfo[],
): ShortcutButton[] {
  throw new Error("shortcut roster projection is not implemented yet (group 2)");
}
