/**
 * Pure model for the bottom function-key bar.
 *
 * The bar is a projection of the live command registry (`Query::Commands`):
 * each button's label and key-cap come from `CommandInfo.title` / `.bindings`,
 * never hardcoded, so a rebound keymap moves the caps with no code change.
 * Rendering lives in `FunctionKeyBar.tsx`; dispatch stays on the shell's one
 * `CoreCommandGateway` (main.tsx routes each id the same way the palette does).
 */
import type { CommandInfo, SettingsSnapshot } from "../generated/api";

/** Left-to-right roster of function-key commands (D12). */
export const FN_BAR_COMMAND_IDS = [
  "view.open",
  "file.edit",
  "file.copy",
  "file.move",
  "file.mkdir",
  "file.trash",
  "shell.open_terminal",
  "find.start",
  "palette.open",
] as const;

/**
 * Right-end menu items. Each id is a real registered command routed through the
 * shared palette routing helper. Help joins once the F1 help-overlay slice lands
 * (no help command exists yet — a dead item would be a stub).
 */
export const FN_BAR_MENU_ITEMS: readonly FnBarMenuItem[] = [
  { label: "Settings", id: "ui.settings_open" },
  { label: "Themes", id: "ui.theme_cycle" },
];

export interface FnBarMenuItem {
  label: string;
  id: string;
}

export interface FnBarButton {
  id: string;
  /** Registry title, e.g. "View". */
  title: string;
  /** Live key-cap from the loaded keymap, e.g. "F3"; "" when unbound. */
  keyCap: string;
  testId: string;
}

/** Slug a command id for a test hook: dots and underscores become hyphens. */
function slugId(id: string): string {
  return id.replace(/[._]/g, "-");
}

/** Stable test hook for a bar button: `view.open` → `fnbar-view-open`. */
export function fnBarButtonTestId(id: string): string {
  return `fnbar-${slugId(id)}`;
}

export const FN_BAR_MENU_TEST_ID = "fnbar-menu";

/** Stable test hook for a menu item: `ui.settings_open` → `fnbar-menu-ui-settings-open`. */
export function fnBarMenuItemTestId(id: string): string {
  return `fnbar-menu-${slugId(id)}`;
}

/**
 * Project the command registry onto the fixed roster.
 *
 * A missing command still renders (title falls back to its id) and an unbound
 * one renders an empty cap — the button always dispatches by id, so the bar
 * degrades to a plain labelled button rather than crashing on a stripped keymap.
 */
export function fnBarButtons(
  commands: readonly CommandInfo[],
  roster: readonly string[] = FN_BAR_COMMAND_IDS,
): FnBarButton[] {
  const byId = new Map(commands.map((command) => [command.id, command]));
  return roster.map((id) => {
    const info = byId.get(id);
    return {
      id,
      title: info?.title ?? id,
      keyCap: info?.bindings[0] ?? "",
      testId: fnBarButtonTestId(id),
    };
  });
}

/** Resolve bar visibility from the settings snapshot read before first render. */
export function fnBarHiddenFromSettings(settings: SettingsSnapshot | null): boolean {
  return settings?.ui.fn_bar_hidden ?? false;
}
