/**
 * Commands that only move the cursor or change selection marks — the listing
 * path, tab set, and totals are unchanged, so a full Workspace reload (and the
 * panel remount flicker that follows) is wasted work. The active tab's window
 * is re-queried instead.
 */
export function isCursorOrSelectionOnly(commandId: string): boolean {
  return commandId.startsWith("cursor.") || commandId.startsWith("select.");
}
