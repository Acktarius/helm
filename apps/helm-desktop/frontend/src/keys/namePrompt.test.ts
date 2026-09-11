import { describe, expect, it } from "vitest";

import {
  confirmedNameArgs,
  namePromptTitle,
  requiresInlineRename,
  requiresNamePrompt,
} from "./namePrompt";

describe("name prompt gate", () => {
  it("requires a dialog name before dispatching mkdir and create", () => {
    expect(requiresNamePrompt("file.mkdir")).toBe(true);
    expect(requiresNamePrompt("file.create")).toBe(true);
  });

  it("routes file.rename to the inline editor instead of the name dialog", () => {
    // `pane-inline-rename`: rename's name comes from the row's inline editor
    // (RenameArgs + captured identity), so the generic dialog must not claim it.
    expect(requiresNamePrompt("file.rename")).toBe(false);
    expect(requiresInlineRename("file.rename")).toBe(true);
  });

  it("does not route the non-editing name-requiring commands to the inline editor", () => {
    expect(requiresInlineRename("file.mkdir")).toBe(false);
    expect(requiresInlineRename("file.create")).toBe(false);
    expect(requiresInlineRename("file.copy")).toBe(false);
  });

  it("does not require a name for copy, move, or permanent delete", () => {
    expect(requiresNamePrompt("file.copy")).toBe(false);
    expect(requiresNamePrompt("file.move")).toBe(false);
    expect(requiresNamePrompt("file.delete_permanent")).toBe(false);
  });

  it("does not route hotlist.go through the generic name prompt", () => {
    // hotlist.go opens HotlistOverlay via ChordResolver's needsHotlist —
    // NamePrompt must never claim it.
    expect(requiresNamePrompt("hotlist.go")).toBe(false);
  });

  it("titles mkdir / create distinctly", () => {
    expect(namePromptTitle("file.mkdir")).toBe("New folder");
    expect(namePromptTitle("file.create")).toBe("New file");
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
   * ConflictPolicy for mkdir/rename is Ask in core; file.create uses Fail
   * (design exception). The frontend must not invent a policy field —
   * name-prompt Execute carries `{ name }` only.
   */
  it("supplies only { name } on submit — policy stays in core", () => {
    const args = confirmedNameArgs("docs");
    expect(args).toEqual({ name: "docs" });
    expect(Object.keys(args!)).toEqual(["name"]);
  });
});
