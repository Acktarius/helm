import { describe, expect, it } from "vitest";

import type { CommandInfo } from "../generated/api";
import { trashKeyCap } from "./shortcutRoster";

function command(id: string, title: string, bindings: string[]): CommandInfo {
  return { id, title, bindings, category: "File", args_schema: {} };
}

/**
 * Group 1 red tests for "Delete alias selection" (workspace-shell-redesign
 * tasks.md 1.2, item 3): for `file.trash`, "Delete" wins only when it is one
 * of the command's actual live bindings; otherwise another real binding is
 * shown; otherwise the cap is empty. All three expected caps are read back
 * off the same fixture bindings passed in, not hardcoded separately.
 */
describe("trashKeyCap — Delete alias selection", () => {
  it("prefers Delete when file.trash is actually bound to it", () => {
    const bindings = ["F8", "Delete"];
    const registry: CommandInfo[] = [command("file.trash", "Move to Trash", bindings)];
    expect(trashKeyCap(registry)).toBe(bindings.find((b) => b === "Delete"));
  });

  it("falls back to another real binding when Delete is not bound", () => {
    const bindings = ["F8"];
    const registry: CommandInfo[] = [command("file.trash", "Move to Trash", bindings)];
    expect(trashKeyCap(registry)).toBe(bindings[0]);
    expect(trashKeyCap(registry)).not.toBe("Delete");
  });

  it("is empty when file.trash has no binding at all", () => {
    const registry: CommandInfo[] = [command("file.trash", "Move to Trash", [])];
    expect(trashKeyCap(registry)).toBe("");
  });

  it("is empty when file.trash is absent from the registry entirely", () => {
    expect(trashKeyCap([])).toBe("");
  });
});
