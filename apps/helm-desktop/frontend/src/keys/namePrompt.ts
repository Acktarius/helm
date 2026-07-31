/**
 * Gate for file commands that need a UI-collected name before Execute.
 *
 * Core's `file.mkdir` / `file.rename` / `file.create` take `NameArgs { name }`.
 * Chord bindings omit the name — the shell must prompt. Copy / move /
 * delete_permanent are selection-based and must not open this prompt.
 *
 * Conflict policy stays in core (Ask for mkdir/rename; Fail for create).
 * This module never carries a policy field.
 */

const NAME_REQUIRING = new Set(["file.mkdir", "file.rename", "file.create"]);

/** True when the resolved command id must collect a name before Execute. */
export function requiresNamePrompt(id: string): boolean {
  return NAME_REQUIRING.has(id);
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
