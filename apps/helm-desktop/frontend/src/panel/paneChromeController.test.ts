import { describe, expect, it } from "vitest";
import { CoreCommandGateway } from "../coreCommandGateway";
import type { WorkspaceSnapshot } from "../generated/api";

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((yes) => { resolve = yes; });
  return { promise, resolve };
}
import { clearQuickFilterOnEscape } from "./paneChromeController";

const workspace = {
  active_side: "left",
  left: { side: "left", active_tab: 1, tabs: [] },
  right: { side: "right", active_tab: 2, tabs: [] },
} as WorkspaceSnapshot;

describe("quick-filter Escape planner", () => {
  it("clears through an addressed sequence and focuses rows only after refreshed publication", async () => {
    const trace: string[] = [];
    const gateway = new CoreCommandGateway(async (command) => {
      trace.push(typeof command !== "string" && "Execute" in command ? command.Execute.id : "SetFilter");
      return null;
    });
    await clearQuickFilterOnEscape(gateway, {
      pane: "left", tab: 1,
      refreshWorkspace: async () => { trace.push("workspace"); return workspace; },
      refetch: async () => { trace.push("refetch"); return { tab: 1, chrome: {}, window: {} }; },
      publish: () => trace.push("publish"),
      focusRows: () => trace.push("focus"),
    });
    expect(trace).toEqual(["tab.activate", "workspace", "SetFilter", "refetch", "publish", "focus"]);
  });

  it("does not focus rows when refresh fails", async () => {
    let focused = false;
    const gateway = new CoreCommandGateway(async () => null);
    await expect(clearQuickFilterOnEscape(gateway, {
      pane: "left", tab: 1, refreshWorkspace: async () => workspace,
      refetch: async () => { throw new Error("refresh failed"); },
      publish: () => undefined, focusRows: () => { focused = true; },
    })).rejects.toThrow("refresh failed");
    expect(focused).toBe(false);
  });

  it("does not focus or publish a stale refreshed tab", async () => {
    const trace: string[] = [];
    const gateway = new CoreCommandGateway(async () => null);
    const outcome = await clearQuickFilterOnEscape(gateway, {
      pane: "left", tab: 1, refreshWorkspace: async () => workspace,
      refetch: async () => ({ tab: 99, chrome: {}, window: {} }),
      publish: () => trace.push("publish"), focusRows: () => trace.push("focus"),
    });
    expect(outcome).toBe("stale");
    expect(trace).toEqual([]);
  });

  it("focuses only the newest successfully published Escape outcome", async () => {
    const firstRefetch = deferred<{ tab: number; chrome: object; window: object }>();
    const firstTrace: string[] = [];
    const secondTrace: string[] = [];
    const gateway = new CoreCommandGateway(async () => null);
    const first = clearQuickFilterOnEscape(gateway, {
      pane: "left", tab: 1, refreshWorkspace: async () => workspace,
      refetch: () => firstRefetch.promise,
      publish: () => firstTrace.push("publish"), focusRows: () => firstTrace.push("focus"),
    });
    await Promise.resolve();
    await Promise.resolve();
    const second = clearQuickFilterOnEscape(gateway, {
      pane: "left", tab: 1, refreshWorkspace: async () => workspace,
      refetch: async () => ({ tab: 1, chrome: {}, window: {} }),
      publish: () => secondTrace.push("publish"), focusRows: () => secondTrace.push("focus"),
    });
    firstRefetch.resolve({ tab: 1, chrome: {}, window: {} });
    await expect(first).resolves.toBe("superseded");
    await expect(second).resolves.toBe("published");
    expect(firstTrace).toEqual([]);
    expect(secondTrace).toEqual(["publish", "focus"]);
  });

});
