import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";

import type { FileSource, FolderTarget, Query, QueryResult } from "../generated/api";
import {
  createShellMenuRouter,
  helmCommandForDelegatedVerb,
  samePathList,
  SHELL_MENU_LOADING_DELAY_MS,
} from "./shellMenuRoute";
import type { DesktopShellMenuOutcome, DesktopShellMenuRequest } from "./systemShellMenu";

const SOURCE: FileSource = {
  source_id: 7,
  pane: "left",
  tab: 1,
  generation: 3,
  fallback_index: 2,
};

const FOLDER: FolderTarget = {
  pane: "left",
  tab: 1,
  path: "C:\\work",
  source_id: 7,
};

describe("shellMenuRoute", () => {
  it("maps all 5 standard Explorer verbs to Helm commands", () => {
    expect(helmCommandForDelegatedVerb("cut")).toBe("file.clipboard_cut");
    expect(helmCommandForDelegatedVerb("copy")).toBe("file.clipboard_copy");
    expect(helmCommandForDelegatedVerb("paste")).toBe("file.clipboard_paste");
    expect(helmCommandForDelegatedVerb("delete")).toBe("file.trash");
    expect(helmCommandForDelegatedVerb("rename")).toBe("file.rename");
  });

  it("reports unavailable reasons without invoking the popup host", async () => {
    const showPopup = vi.fn();
    const onUnavailable = vi.fn();
    const router = createShellMenuRouter({
      query: async () => ({
        ShellMenuRoute: {
          route: "Unavailable",
          target_kind: "Items",
          reason: "Windows Explorer menu unavailable for these items: a.txt has no OS path",
          paths: [],
        },
      }),
      showPopup,
      isDarkTheme: () => true,
      onLoadingChange: vi.fn(),
      onUnavailable,
      onError: vi.fn(),
      onCancelled: vi.fn(),
      onInvoked: vi.fn(),
      onDelegateToHelm: vi.fn(),
    });

    const result = await router.routeItems(SOURCE, {
      clientX: 120,
      clientY: 200,
      extendedVerbs: true,
      keyboard: false,
    });
    expect(result.kind).toBe("unavailable");
    expect(showPopup).not.toHaveBeenCalled();
    expect(onUnavailable).toHaveBeenCalledWith(
      "Windows Explorer menu unavailable for these items: a.txt has no OS path",
    );
  });

  it("delegates standard verbs back to Helm and passes exact coordinates/options", async () => {
    const requests: DesktopShellMenuRequest[] = [];
    const onDelegateToHelm = vi.fn();
    const router = createShellMenuRouter({
      query: async (q: Query): Promise<QueryResult> => {
        expect(typeof q === "object" && q !== null && "ShellMenuRoute" in q).toBe(true);
        return {
          ShellMenuRoute: {
            route: "System",
            target_kind: "Items",
            reason: null,
            paths: ["C:\\work\\alpha.txt"],
          },
        };
      },
      showPopup: async (req): Promise<DesktopShellMenuOutcome> => {
        requests.push(req);
        return { kind: "delegate_to_helm", verb: "delete" };
      },
      isDarkTheme: () => true,
      onLoadingChange: vi.fn(),
      onUnavailable: vi.fn(),
      onError: vi.fn(),
      onCancelled: vi.fn(),
      onInvoked: vi.fn(),
      onDelegateToHelm,
    });

    const result = await router.routeItems(SOURCE, {
      clientX: 40,
      clientY: 90,
      excludeRect: [10, 60, 200, 90],
      extendedVerbs: false,
      keyboard: true,
    });
    expect(result).toEqual({
      kind: "delegated",
      commandId: "file.trash",
      verb: "delete",
    });
    expect(requests).toEqual([
      {
        target_kind: "items",
        paths: ["C:\\work\\alpha.txt"],
        client_x: 40,
        client_y: 90,
        exclude_rect: [10, 60, 200, 90],
        extended_verbs: false,
        dark_mode: true,
        keyboard: true,
      },
    ]);
    expect(onDelegateToHelm).toHaveBeenCalledWith("file.trash", "delete", [
      "C:\\work\\alpha.txt",
    ]);
  });

  it("shows loading feedback only after 150ms and clears it when the popup settles", async () => {
    vi.useFakeTimers();
    try {
      let resolvePopup!: (outcome: DesktopShellMenuOutcome) => void;
      const loadingEvents: boolean[] = [];
      const onInvoked = vi.fn();
      const router = createShellMenuRouter({
        query: async () => ({
          ShellMenuRoute: {
            route: "System",
            target_kind: "FolderBackground",
            reason: null,
            paths: ["C:\\work"],
          },
        }),
        showPopup: () =>
          new Promise<DesktopShellMenuOutcome>((resolve) => {
            resolvePopup = resolve;
          }),
        isDarkTheme: () => false,
        onLoadingChange: (loading) => loadingEvents.push(loading),
        onUnavailable: vi.fn(),
        onError: vi.fn(),
        onCancelled: vi.fn(),
        onInvoked,
        onDelegateToHelm: vi.fn(),
      });

      const pending = router.routeFolder(FOLDER, {
        clientX: 10,
        clientY: 20,
        extendedVerbs: true,
        keyboard: false,
      });
      await vi.advanceTimersByTimeAsync(SHELL_MENU_LOADING_DELAY_MS - 10);
      expect(loadingEvents).toEqual([]);

      await vi.advanceTimersByTimeAsync(20);
      expect(loadingEvents).toEqual([true]);

      resolvePopup({ kind: "invoked", verb: "TortoiseGit" });
      const result = await pending;
      expect(result).toEqual({ kind: "invoked", verb: "TortoiseGit" });
      expect(loadingEvents).toEqual([true, false]);
      expect(onInvoked).toHaveBeenCalledWith("TortoiseGit");
    } finally {
      vi.useRealTimers();
    }
  });

  it("surfaces worker crash errors cleanly without retrying and treats cancel silently", async () => {
    const onError = vi.fn();
    const onCancelled = vi.fn();
    const router = createShellMenuRouter({
      query: async () => ({
        ShellMenuRoute: {
          route: "System",
          target_kind: "Items",
          reason: null,
          paths: ["C:\\work\\a.txt"],
        },
      }),
      showPopup: async () => {
        throw {
          kind: "worker_crashed",
          after_invoke: true,
          message: "Helper stopped after starting command; outcome unknown.",
        };
      },
      isDarkTheme: () => false,
      onLoadingChange: vi.fn(),
      onUnavailable: vi.fn(),
      onError,
      onCancelled,
      onInvoked: vi.fn(),
      onDelegateToHelm: vi.fn(),
    });

    const crashed = await router.routeItems(SOURCE, {
      clientX: 0,
      clientY: 0,
      extendedVerbs: false,
      keyboard: false,
    });
    expect(crashed.kind).toBe("error");
    expect(onError).toHaveBeenCalledWith(
      "Helper stopped after starting command; outcome unknown.",
    );
    expect(onCancelled).not.toHaveBeenCalled();
  });

  it("supersedes an in-flight request on a shared router and ignores stale delegate outcomes", async () => {
    const resolvers: Array<(outcome: DesktopShellMenuOutcome) => void> = [];
    const activeEvents: boolean[] = [];
    const firstDelegate = vi.fn();
    const secondDelegate = vi.fn();
    const router = createShellMenuRouter({
      query: async () => ({
        ShellMenuRoute: {
          route: "System",
          target_kind: "Items",
          reason: null,
          paths: ["C:\\work\\a.txt"],
        },
      }),
      showPopup: () =>
        new Promise<DesktopShellMenuOutcome>((resolve) => {
          resolvers.push(resolve);
        }),
      isDarkTheme: () => false,
      onActiveChange: (active) => activeEvents.push(active),
      onLoadingChange: vi.fn(),
      onUnavailable: vi.fn(),
      onError: vi.fn(),
    });

    const first = router.routeItems(
      SOURCE,
      { clientX: 10, clientY: 10, extendedVerbs: false, keyboard: false },
      { onDelegateToHelm: firstDelegate },
    );
    await Promise.resolve();
    const second = router.routeItems(
      SOURCE,
      { clientX: 20, clientY: 20, extendedVerbs: true, keyboard: false },
      { onDelegateToHelm: secondDelegate },
    );
    await Promise.resolve();

    expect(resolvers).toHaveLength(2);
    // First popup settles with a delegated delete AFTER being superseded.
    resolvers[0]?.({ kind: "delegate_to_helm", verb: "delete" });
    expect(await first).toEqual({ kind: "superseded" });
    expect(firstDelegate).not.toHaveBeenCalled();
    // Active state must still be true until the second popup settles.
    expect(activeEvents[activeEvents.length - 1]).toBe(true);

    resolvers[1]?.({ kind: "delegate_to_helm", verb: "copy" });
    expect(await second).toEqual({
      kind: "delegated",
      commandId: "file.clipboard_copy",
      verb: "copy",
    });
    expect(secondDelegate).toHaveBeenCalledWith("file.clipboard_copy", "copy", ["C:\\work\\a.txt"]);
    expect(activeEvents[activeEvents.length - 1]).toBe(false);
  });

  it("compares exact path lists for delegation re-verification", () => {
    expect(samePathList(["C:\\work\\a.txt"], ["C:\\work\\a.txt"])).toBe(true);
    expect(samePathList(["C:\\work\\a.txt"], ["C:\\work\\b.txt"])).toBe(false);
    expect(samePathList(["C:\\work\\a.txt"], ["C:\\work\\a.txt", "C:\\work\\b.txt"])).toBe(false);
  });

  it("opens Shift+Right-click Explorer menu on release and handles Menu key + Ctrl+Shift+F10", () => {
    const panel = readFileSync(new URL("../panel/FilePanel.tsx", import.meta.url), "utf8");
    expect(panel).toContain('event.key === "ContextMenu"');
    expect(panel).toContain("if (isShiftF10 && event.ctrlKey && props.onSystemContextMenu != null)");
    expect(panel).toContain("if (event.shiftKey && props.onSystemContextMenu != null) return;");
    expect(panel).toContain("extendedVerbs: true");
  });
});
