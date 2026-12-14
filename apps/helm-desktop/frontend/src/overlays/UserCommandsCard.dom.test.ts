// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { render } from "solid-js/web";
import type { UserCommandDefinition, UserCommandsSnapshot } from "../generated/api";
import { UserCommandsCard } from "./UserCommandsCard";
import { searchSettings } from "./settingsSearch";

describe("UserCommandsCard", () => {
  it("renders explanation with Applies immediately, adds a VCS preset, toggles pin, and resets", async () => {
    const host = document.createElement("div");
    document.body.appendChild(host);

    const savedCalls: UserCommandDefinition[][] = [];
    const pinnedCalls: string[][] = [];
    const snapshot: UserCommandsSnapshot = {
      commands: [
        {
          id: "git-status",
          title: "Git: Status (short)",
          program: "git",
          args: ["status", "-sb"],
          cwd: { kind: "active_dir" },
          run_mode: "capture",
          confirm: false,
          pinned: false,
        },
      ],
      path: "C:\\Users\\test\\AppData\\Roaming\\helm\\commands.toml",
      load_error: null,
    };

    const dispose = render(
      () =>
        UserCommandsCard({
          snapshot,
          pinnedCommands: [],
          onSaveCommands: async (defs) => {
            savedCalls.push(defs);
          },
          onSetPinnedCommands: async (pins) => {
            pinnedCalls.push(pins);
          },
        }),
      host,
    );

    try {
      expect(host.textContent).toContain("Applies immediately.");
      expect(host.textContent).toContain("Git: Status (short)");

      const pinBtn = host.querySelector<HTMLButtonElement>('[data-testid="user-cmd-pin-git-status"]');
      expect(pinBtn).not.toBeNull();
      pinBtn!.click();
      await Promise.resolve();
      expect(pinnedCalls).toEqual([["user:git-status"]]);

      const presetBtn = host.querySelector<HTMLButtonElement>('[data-testid="user-cmd-preset-svn-update"]');
      expect(presetBtn).not.toBeNull();
      presetBtn!.click();
      await Promise.resolve();
      expect(savedCalls).toHaveLength(1);
      expect(savedCalls[0]?.some((d) => d.id === "svn-update")).toBe(true);

      const resetBtn = host.querySelector<HTMLButtonElement>('[data-testid="user-cmd-reset"]');
      expect(resetBtn).not.toBeNull();
      resetBtn!.click();
      await Promise.resolve();
      expect(savedCalls[savedCalls.length - 1]).toEqual([]);

      const foundByToml = searchSettings("commands.toml");
      expect(foundByToml.some((e) => e.id === "tools.user-commands")).toBe(true);
      const foundByPin = searchSettings("pinned");
      expect(foundByPin.some((e) => e.id === "tools.user-commands")).toBe(true);
    } finally {
      dispose();
      host.remove();
    }
  });
});
