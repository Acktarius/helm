import { describe, expect, it } from "vitest";
import type { CommandInfo, UserCommandSnapshot } from "../generated/api";
import {
  MAX_INLINE_PINNED_TOOLBAR,
  USER_COMMAND_PIN_PREFIX,
  USER_COMMAND_PRESETS,
  formatArgsLines,
  mergeUserCommandsForPalette,
  parseArgsLines,
  splitPinnedToolbarActions,
} from "./userCommands";

function sampleUserCommand(id: string, title: string, pinned = false): UserCommandSnapshot {
  return {
    id,
    title,
    program: "git",
    args: ["status", "-sb"],
    cwd: { kind: "active_dir" },
    run_mode: "capture",
    confirm: false,
    pinned,
  };
}

describe("userCommands helpers", () => {
  it("exposes cross-platform Git and SVN presets", () => {
    const ids = USER_COMMAND_PRESETS.map((p) => p.id);
    expect(ids).toContain("git-status");
    expect(ids).toContain("git-pull");
    expect(ids).toContain("git-push");
    expect(ids).toContain("svn-status");
    expect(ids).toContain("svn-update");
  });

  it("caps inline toolbar pinned actions at MAX_INLINE_PINNED_TOOLBAR and overflows the rest", () => {
    const userCommands = Array.from({ length: 6 }, (_, i) =>
      sampleUserCommand(`cmd-${i + 1}`, `Cmd ${i + 1}`, true),
    );
    const pinnedIds = userCommands.map((c) => `${USER_COMMAND_PIN_PREFIX}${c.id}`);
    const commands: CommandInfo[] = [];

    const split = splitPinnedToolbarActions(pinnedIds, userCommands, commands);
    expect(split.inline).toHaveLength(MAX_INLINE_PINNED_TOOLBAR);
    expect(split.overflow).toHaveLength(2);
    expect(split.inline[0]).toMatchObject({ id: "user:cmd-1", label: "Cmd 1" });
    expect(split.overflow[1]).toMatchObject({ id: "user:cmd-6", label: "Cmd 6" });
  });

  it("merges matching saved user commands into the palette list", () => {
    const userCommands = [
      sampleUserCommand("git-status", "Git: Status (short)"),
      sampleUserCommand("svn-update", "SVN: Update"),
    ];
    const merged = mergeUserCommandsForPalette([], userCommands, "svn");
    expect(merged).toHaveLength(1);
    expect(merged[0]?.id).toBe("user:svn-update");
    expect(merged[0]?.title).toBe("SVN: Update");
  });

  it("round-trips multiline argument lists cleanly without shell parsing", () => {
    const args = ["--inspect", "{cursor_path}", "literal with spaces & quotes \"hi\""];
    expect(parseArgsLines(formatArgsLines(args))).toEqual(args);
  });
});
