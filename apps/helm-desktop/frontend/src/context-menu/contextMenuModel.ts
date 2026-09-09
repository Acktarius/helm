import type { CommandInfo } from "../generated/api";

export interface ContextMenuRosterCommand {
  kind: "command";
  id: string;
}

export interface ContextMenuSeparator {
  kind: "separator";
  testId: string;
}

export interface ContextMenuCommand extends ContextMenuRosterCommand {
  title: string;
  shortcut: string;
  testId: string;
}

export type ContextMenuRosterEntry = ContextMenuRosterCommand | { kind: "separator" };
export type ContextMenuEntry = ContextMenuCommand | ContextMenuSeparator;

export const CONTEXT_MENU_TEST_ID = "context-menu";

/** Desktop-owned order; command labels and bindings still come from the live registry. */
export const CONTEXT_MENU_ROSTER: readonly ContextMenuRosterEntry[] = [
  { kind: "command", id: "nav.enter" },
  { kind: "command", id: "view.open" },
  { kind: "command", id: "file.edit" },
  { kind: "command", id: "file.open_with" },
  { kind: "separator" },
  { kind: "command", id: "file.clipboard_copy" },
  { kind: "command", id: "file.clipboard_cut" },
  { kind: "command", id: "file.clipboard_paste" },
  { kind: "separator" },
  { kind: "command", id: "file.copy" },
  { kind: "command", id: "file.move" },
  { kind: "command", id: "file.rename" },
  { kind: "command", id: "file.trash" },
  { kind: "separator" },
  { kind: "command", id: "file.copy_path" },
  { kind: "command", id: "file.copy_names" },
  { kind: "command", id: "select.toggle_size" },
  { kind: "separator" },
  { kind: "command", id: "file.properties" },
];

function slugId(id: string): string {
  return id.replace(/[._]/g, "-");
}

export function contextMenuItemTestId(id: string): string {
  return `context-menu-${slugId(id)}`;
}

export function contextMenuSeparatorTestId(index: number): string {
  return `context-menu-separator-${index}`;
}

export function formatContextMenuShortcut(bindings: readonly string[]): string {
  return bindings.join(", ");
}

/** Join the fixed roster to live records, omitting missing commands and empty groups. */
export function projectContextMenu(
  commands: readonly CommandInfo[],
  options?: { parentOnly?: boolean },
): ContextMenuEntry[] {
  const byId = new Map(commands.map((command) => [command.id, command]));
  const groups: ContextMenuCommand[][] = [[]];
  const parentOnlyIds = new Set(["nav.enter"]);

  for (const rosterEntry of CONTEXT_MENU_ROSTER) {
    if (rosterEntry.kind === "separator") {
      groups.push([]);
      continue;
    }
    if (options?.parentOnly && !parentOnlyIds.has(rosterEntry.id)) continue;
    const command = byId.get(rosterEntry.id);
    if (command == null) continue;
    groups[groups.length - 1]?.push({
      kind: "command",
      id: command.id,
      title: command.title,
      shortcut: formatContextMenuShortcut(command.bindings),
      testId: contextMenuItemTestId(command.id),
    });
  }

  return groups
    .filter((group) => group.length > 0)
    .flatMap((group, index) =>
      index === 0
        ? group
        : [{ kind: "separator", testId: contextMenuSeparatorTestId(index) }, ...group],
    );
}
