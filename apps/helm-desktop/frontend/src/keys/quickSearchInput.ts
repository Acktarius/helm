import type { QuickSearchAction, QuickSearchMode } from "../generated/api";
import { isEditableTarget, isTextEntryKey, type TextInputKeyEvent } from "./textInput";

let mode: QuickSearchMode = "typing";
export const filenameSearchMode = () => mode;
export function applyFilenameSearchMode(value: QuickSearchMode) { mode = value; }

export interface FilenameSearchInput { action: QuickSearchAction; text?: string }

/** A candidate only: bound commands retain priority over printable text. */
export function filenameSearchInput(event: TextInputKeyEvent, choice: QuickSearchMode, active: boolean): FilenameSearchInput | null {
  if (choice === "off" || isTextEntryKey(event) || isEditableTarget(event.target) || event.metaKey) return null;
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
