/**
 * Gate for file commands that need a UI-collected name before Execute.
 *
 * Core's `file.mkdir` / `file.create` take `NameArgs { name }`. Chord bindings
 * omit the name — the shell must prompt.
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

const NAME_REQUIRING = new Set(["file.mkdir", "file.create"]);

/** True when the resolved command id must collect a name in the name dialog. */
export function requiresNamePrompt(id: string): boolean {
  return NAME_REQUIRING.has(id);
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
    case "hotlist.create_missing_folder":
      return "New folder";
    case "file.create":
      return "New file";
    default:
      return "Rename";
  }
}
