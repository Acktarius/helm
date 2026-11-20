/**
 * Gate for file commands that need a UI-collected name before Execute.
 *
 * Core's `file.mkdir` / `file.create` take `NameArgs { name }`. Chord bindings
 * omit the name — the shell must prompt. `file.pack` and the pattern
 * selection commands are prompted the same way, each by its own dialog.
 *
 * `file.rename` is deliberately **not** in that set any more
 * (`pane-inline-rename`): it opens the row's inline editor, whose draft is the
 * name. It takes the dedicated `RenameArgs` — the name plus the captured row
 * identity — and it is submitted from the editor, never from this dialog. The
 * one decision of *which* command collects a name where lives here, so the
 * shell route, the chord resolver and the fn-bar cannot disagree about it.
 *
 * Copy / move / delete_permanent are selection-based and must not open this
 * prompt.
 *
 * Conflict policy stays in core (Ask for mkdir/rename; Fail for create).
 * This module never carries a policy field.
 */

import { requiresPatternPrompt } from "../overlays/patternPrompt";

/**
 * Which argument dialog a prompted command opens. `file.pack` (`NameArgs`)
 * gets the Pack dialog (archive name + format, destination = other pane);
 * `select.pattern` / `select.pattern_deselect` (`PatternArgs`) get the
 * pattern dialog (UX-02). Their chords and palette rows carry no argument,
 * so — like mkdir/create — the shell must prompt before Execute.
 */
export type ArgumentPromptKind = "name" | "pack" | "pattern";

const PROMPT_KIND: Readonly<Record<string, ArgumentPromptKind>> = {
  "file.mkdir": "name",
  "file.create": "name",
  "file.pack": "pack",
};

/** The dialog `id` opens, or null when it needs none. */
export function argumentPromptKind(id: string): ArgumentPromptKind | null {
  if (requiresPatternPrompt(id)) return "pattern";
  return PROMPT_KIND[id] ?? null;
}

/**
 * True when the resolved command id must collect its argument in a dialog
 * (name, pack or pattern — see {@link argumentPromptKind}) before Execute.
 */
export function requiresNamePrompt(id: string): boolean {
  return argumentPromptKind(id) != null;
}

/**
 * True when the resolved command id must open the row's inline rename editor.
 *
 * The editor is not a name dialog: it is anchored to one captured row, it
 * validates that row's listing identity, and it submits `RenameArgs`. Nothing
 * else routes here.
 */
export function requiresInlineRename(id: string): boolean {
  return id === "file.rename";
}

/**
 * Trim and validate a prompted name for `Execute` args.
 * Empty / whitespace-only → null (caller must not dispatch).
 */
export function confirmedNameArgs(raw: string): { name: string } | null {
  const name = raw.trim();
  if (name.length === 0) {
    return null;
  }
  return { name };
}

/** Dialog title for a name-requiring command. */
export function namePromptTitle(commandId: string): string {
  switch (commandId) {
    case "file.mkdir":
      return "New folder";
    case "file.create":
      return "New file";
    default:
      return "Rename";
  }
}
