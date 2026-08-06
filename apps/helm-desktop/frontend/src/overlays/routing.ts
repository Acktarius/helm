/**
 * Shared post-execute overlay routing for chord resolve and palette confirm.
 *
 * UI entry-point no-ops (`palette.open`, `nav.history_list`,
 * `panel.drive_menu`, `ui.settings_open`) and name-needed `hotlist.go` all
 * open shell chrome after the command id is known — the shell must not
 * special-case only the key path.
 */

import { requiresHotlistPicker } from "./hotlist";

export type ShellOverlayTarget = "palette" | "history" | "hotlist" | "locations" | "settings";

/** Which overlay the shell should open for this command id, if any. */
export function shellOverlayForCommand(id: string): ShellOverlayTarget | null {
  if (id === "palette.open") return "palette";
  if (id === "nav.history_list") return "history";
  if (requiresHotlistPicker(id)) return "hotlist";
  if (id === "panel.drive_menu") return "locations";
  if (id === "ui.settings_open") return "settings";
  return null;
}

/**
 * Palette confirm may Execute most commands, but `hotlist.go` needs a name —
 * open the picker instead (same as the chord `needsHotlist` path).
 */
export function shouldExecuteFromPalette(id: string): boolean {
  return !requiresHotlistPicker(id);
}
