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
 * `FunctionKeyBar.tsx` renders this projection; the fn-bar's own
 * `fnBar.ts` model stays in place for the pre-existing help/overlay tests
 * that still assert its ids, and this module reuses its `fnBarButtonTestId`
 * so the bar's `data-testid` hooks (`fnbar-view-open`, …) stay stable across
 * the roster change.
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

/**
 * The one destructive roster id. It is also the only id with a preferred
 * key-cap alias (see {@link trashKeyCap}), and the only cap the reference
 * draws in the danger colour rather than the action colour — one constant so
 * the projector and `FunctionKeyBar.tsx` cannot drift apart on which id that is.
 */
export const SHORTCUT_DESTRUCTIVE_COMMAND_ID = "file.trash";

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
export function trashKeyCap(commands: readonly CommandInfo[]): string {
  const bindings = commands.find((command) => command.id === SHORTCUT_DESTRUCTIVE_COMMAND_ID)?.bindings ?? [];
  return bindings.find((binding) => binding === "Delete") ?? bindings[0] ?? "";
}

/** Project the eight-id roster: compact title from the typed map, rest from the live registry. */
export function shortcutRosterButtons(
  commands: readonly CommandInfo[],
): ShortcutButton[] {
  const byId = new Map(commands.map((command) => [command.id, command]));
  return SHORTCUT_ROSTER_COMMAND_IDS.map((id) => {
    const info = byId.get(id);
    return {
      id,
      compactTitle: SHORTCUT_COMPACT_TITLES[id],
      fullTitle: info?.title ?? id,
      // Trash is the one id with an alias preference: "Delete" wins over the
      // first binding when it is actually bound. Everything else takes the
      // live keymap's first binding, or "" when unbound.
      keyCap:
        id === SHORTCUT_DESTRUCTIVE_COMMAND_ID
          ? trashKeyCap(commands)
          : (info?.bindings[0] ?? ""),
    };
  });
}
