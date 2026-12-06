import type { QuickSearchAction, QuickSearchMode } from "../generated/api";
import { isEditableTarget, isTextEntryKey, type TextInputKeyEvent } from "./textInput";

let mode: QuickSearchMode = "typing";
export const filenameSearchMode = () => mode;
export function applyFilenameSearchMode(value: QuickSearchMode) { mode = value; }

export interface FilenameSearchInput { action: QuickSearchAction; text?: string }

/**
 * Right Alt (AltGr / Ctrl+Alt on European Windows layouts, or AltRight on US
 * layouts) + a printable key opens the pane's incremental Quick Filter seeded
 * with that letter.
 *
 * On Windows European layouts Chromium sets `getModifierState("AltGraph")` and
 * may clear both `ctrlKey` and `altKey` on the printable keydown, so we check
 * `AltGraph` and tracked `rightAltDown` directly rather than requiring `altKey`.
 * Uses `event.code` for AltGr-remapped letters (e.g. Slovenian Right Alt+F →
 * `[` / Right Alt+D → `Đ`) so filtering starts with the intended letter while
 * preserving QWERTZ/AZERTY plain letters (`event.key`).
 */
export function quickFilterSeedInput(event: TextInputKeyEvent, rightAltDown: boolean): string | null {
  if (
    isEditableTarget(event.target) ||
    event.metaKey ||
    event.isComposing ||
    event.keyCode === 229 ||
    event.key === "Dead" ||
    event.key === "Process"
  ) {
    return null;
  }
  const altGraph = event.getModifierState?.("AltGraph") === true;
  const rightAltOrCtrlAlt = altGraph || (event.ctrlKey && event.altKey) || (rightAltDown && !event.ctrlKey);
  if (!rightAltOrCtrlAlt) return null;
  if (/^[a-zA-Z0-9]$/.test(event.key)) return event.key;
  const letter = event.code ? /^Key([A-Z])$/.exec(event.code) : null;
  if (letter) return event.shiftKey ? letter[1]! : letter[1]!.toLowerCase();
  const digit = event.code ? /^Digit([0-9])$/.exec(event.code) : null;
  if (digit) return digit[1]!;
  if ([...event.key].length === 1 && !/\p{Cc}/u.test(event.key)) return event.key;
  return null;
}

/** A candidate only: bound commands retain priority over printable text. */
export function filenameSearchInput(event: TextInputKeyEvent, choice: QuickSearchMode, active: boolean): FilenameSearchInput | null {
  if (
    choice === "off" ||
    isTextEntryKey(event) ||
    isEditableTarget(event.target) ||
    event.metaKey ||
    event.getModifierState?.("AltGraph") === true
  ) {
    return null;
  }
  if (active && !event.ctrlKey && !event.altKey) {
    if (event.key === "Backspace") return { action: "backspace" };
    if (event.key === "Escape") return { action: "clear" };
  }
  if (active && event.ctrlKey && !event.altKey) {
    if (event.key === "ArrowDown") return { action: "next" };
    if (event.key === "ArrowUp") return { action: "previous" };
  }
  const typing = choice === "typing" ? !event.ctrlKey && !event.altKey : event.ctrlKey && event.altKey;
  if (!typing || [...event.key].length !== 1 || /\p{Cc}/u.test(event.key)) return null;
  return { action: "text", text: event.key };
}
