import { describe, expect, it } from "vitest";

import {
  confirmedNameArgs,
  requiresNamePrompt,
} from "./namePrompt";

describe("name prompt gate", () => {
  it("requires a name before dispatching mkdir and rename", () => {
    expect(requiresNamePrompt("file.mkdir")).toBe(true);
    expect(requiresNamePrompt("file.rename")).toBe(true);
  });

  it("does not require a name for copy, move, or permanent delete", () => {
    expect(requiresNamePrompt("file.copy")).toBe(false);
    expect(requiresNamePrompt("file.move")).toBe(false);
    expect(requiresNamePrompt("file.delete_permanent")).toBe(false);
  });

  it("builds Execute args from a confirmed non-empty name", () => {
    expect(confirmedNameArgs("docs")).toEqual({ name: "docs" });
    expect(confirmedNameArgs("  folder  ")).toEqual({ name: "folder" });
  });

  it("rejects empty or whitespace-only names so nothing is dispatched", () => {
    expect(confirmedNameArgs("")).toBeNull();
    expect(confirmedNameArgs("   ")).toBeNull();
  });

  /**
   * ConflictPolicy::Ask is applied in core for all five file.* commands
   * (workspace/commands.rs). The frontend must not invent a policy field —
   * mkdir/rename Execute carries `{ name }` only.
   */
  it("supplies only { name } on submit — Ask policy stays in core", () => {
    const args = confirmedNameArgs("docs");
    expect(args).toEqual({ name: "docs" });
    expect(Object.keys(args!)).toEqual(["name"]);
  });
});
