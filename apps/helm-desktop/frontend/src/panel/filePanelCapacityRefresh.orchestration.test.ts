import { createRoot, createSignal } from "solid-js";
import { describe, expect, it } from "vitest";
import { CoreCommandGateway } from "../coreCommandGateway";
import type { PaneChromeSnapshot, Query, QueryResult, WindowResult, WorkspaceSnapshot } from "../generated/api";
import { createFilePanelSortOrchestrator } from "./filePanelSortOrchestrator";
import { createTabBoundPanelProjection } from "./tabBoundPanelProjection";
import type { WindowRequest } from "./window";

const oldRequest = { offset: 0, len: 20 };
const newRequest = { offset: 20, len: 20 };

const chrome = (path: string, availableBytes: number, filter = "committed"): PaneChromeSnapshot => ({
  breadcrumbs: [{ label: path, target: path }],
  capacity: { available_bytes: availableBytes, total_bytes: 100 },
  filter,
  path,
  provider_kind: "Virtual",
  provider_label: "Fixture",
  sort_key: "Name",
  sort_direction: "Asc",
});

const windowResult = (name: string): WindowResult => ({
  complete: true,
  cursor_index: 0,
  enumeration_phase: "Complete",
  generation: 1,
  listing_error: null,
  total: 1,
  rows: [{ name, size: 1, mtime: 0, is_dir: false, is_symlink: false, is_hidden: false, selected: false }],
});

const workspace = (): WorkspaceSnapshot => ({
  active_side: "left",
  left: { side: "left", active_tab: 3, tabs: [] },
  right: { side: "right", active_tab: 4, tabs: [] },
}) as WorkspaceSnapshot;

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<T>((onResolve, onReject) => {
    resolve = onResolve;
    reject = onReject;
  });
  return { promise, resolve, reject };
}

function fixture(queryCore: (query: Query) => Promise<QueryResult>) {
  return createRoot((dispose) => {
    const [tab, setTab] = createSignal(3);
    const state = createTabBoundPanelProjection(tab);
    const failures: string[] = [];
    state.publish(3, chrome("/cold", 90), windowResult("old-row"), oldRequest);
    state.editDraft("draft-in-progress");
    const options = {
      queryCore,
      commandGateway: new CoreCommandGateway(async () => null),
      pane: () => "left" as const,
      tab,
      refreshWorkspace: async () => workspace(),
      chrome: state.chrome,
      window: state.window,
      publish: (projection: { tab: number; chrome: PaneChromeSnapshot; window: WindowResult }, request: WindowRequest, chromeFresh: boolean) => {
        state.publish(projection.tab, projection.chrome, projection.window, request, chromeFresh);
      },
      publishChrome: state.publishChrome,
      fail: (message: string) => failures.push(message),
    };
    const orchestrator = createFilePanelSortOrchestrator(options);
    const refreshChrome = () => orchestrator.refreshChrome();
    return { dispose, failures, orchestrator, refreshChrome, setTab, state };
  });
}

describe("capacity-only pane chrome refresh orchestration", () => {
  it("merges chrome while preserving rows, held request, and draft, and rejects a wrong tab", () => {
    const value = fixture(async () => { throw new Error("query not expected"); });
    const rows = value.state.window();
    const held = value.state.held();
    expect(value.state.publishChrome(3, chrome("/warm", 25, "new-committed"))).toBe(true);
    expect(value.state.chrome()?.path).toBe("/warm");
    expect(value.state.window()).toBe(rows);
    expect(value.state.held()).toBe(held);
    expect(value.state.draft()).toBe("draft-in-progress");

    expect(value.state.publishChrome(4, chrome("/wrong-tab", 10))).toBe(false);
    expect(value.state.chrome()?.path).toBe("/warm");
    value.dispose();
  });

  it.each(["capacity-first", "window-first"] as const)(
    "keeps the newest window when the %s request completes first",
    async (order) => {
      const capacity = deferred<QueryResult>();
      const window = deferred<QueryResult>();
      const value = fixture((query) => {
        if (typeof query !== "string" && "PaneChrome" in query) return capacity.promise;
        return window.promise;
      });

      const capacityRun = value.refreshChrome();
      const windowRun = value.orchestrator.fetchWindow(newRequest);
      if (order === "capacity-first") {
        capacity.resolve({ PaneChrome: chrome("/warm", 25) });
        await capacityRun;
        window.resolve({ Window: windowResult("new-row") });
        await windowRun;
      } else {
        window.resolve({ Window: windowResult("new-row") });
        await windowRun;
        capacity.resolve({ PaneChrome: chrome("/warm", 25) });
        await capacityRun;
      }

      expect(value.state.chrome()?.path).toBe("/warm");
      expect(value.state.window()?.rows[0]?.name).toBe("new-row");
      expect(value.state.held()).toEqual(newRequest);
      expect(value.state.draft()).toBe("draft-in-progress");
      expect(value.failures).toEqual([]);
      value.dispose();
    },
  );

  it("skips an optional capacity query while a full projection is active", async () => {
    const fullChrome = deferred<QueryResult>();
    const fullWindow = deferred<QueryResult>();
    const unexpectedCapacity = deferred<QueryResult>();
    let chromeQueries = 0;
    const value = fixture((query) => {
      if (typeof query !== "string" && "PaneChrome" in query) {
        chromeQueries += 1;
        return chromeQueries === 1 ? fullChrome.promise : unexpectedCapacity.promise;
      }
      return fullWindow.promise;
    });

    const fullRun = value.orchestrator.initial(newRequest);
    const capacityRun = value.refreshChrome();
    expect(chromeQueries).toBe(1);
    fullChrome.resolve({ PaneChrome: chrome("/full", 40, "full-filter") });
    fullWindow.resolve({ Window: windowResult("full-row") });
    unexpectedCapacity.resolve({ PaneChrome: chrome("/must-not-publish", 1) });
    await Promise.all([fullRun, capacityRun]);

    expect(value.state.chrome()?.path).toBe("/full");
    expect(value.state.window()?.rows[0]?.name).toBe("full-row");
    expect(value.state.held()).toEqual(newRequest);
    expect(value.failures).toEqual([]);
    value.dispose();
  });

  it("discards a capacity result when a newer full projection starts", async () => {
    const capacity = deferred<QueryResult>();
    const fullChrome = deferred<QueryResult>();
    const fullWindow = deferred<QueryResult>();
    let chromeQueries = 0;
    const value = fixture((query) => {
      if (typeof query !== "string" && "PaneChrome" in query) {
        chromeQueries += 1;
        return chromeQueries === 1 ? capacity.promise : fullChrome.promise;
      }
      return fullWindow.promise;
    });

    const capacityRun = value.refreshChrome();
    const fullRun = value.orchestrator.fetch(newRequest);
    fullChrome.resolve({ PaneChrome: chrome("/full", 40, "full-filter") });
    fullWindow.resolve({ Window: windowResult("full-row") });
    await fullRun;
    capacity.resolve({ PaneChrome: chrome("/stale-capacity", 1) });
    await capacityRun;

    expect(value.state.chrome()?.path).toBe("/full");
    expect(value.state.window()?.rows[0]?.name).toBe("full-row");
    expect(value.state.held()).toEqual(newRequest);
    expect(value.failures).toEqual([]);
    value.dispose();
  });

  it("keeps only the latest capacity result and treats rejection as a no-op", async () => {
    const first = deferred<QueryResult>();
    const second = deferred<QueryResult>();
    const rejected = deferred<QueryResult>();
    let query = 0;
    const value = fixture(() => [first, second, rejected][query++]!.promise);

    const firstRun = value.refreshChrome();
    const secondRun = value.refreshChrome();
    second.resolve({ PaneChrome: chrome("/latest", 20) });
    await secondRun;
    first.resolve({ PaneChrome: chrome("/stale", 80) });
    await firstRun;
    expect(value.state.chrome()?.path).toBe("/latest");

    const rejectedRun = value.refreshChrome();
    rejected.reject(new Error("optional capacity failed"));
    await rejectedRun;
    expect(value.state.chrome()?.path).toBe("/latest");
    expect(value.state.window()?.rows[0]?.name).toBe("old-row");
    expect(value.state.held()).toEqual(oldRequest);
    expect(value.state.draft()).toBe("draft-in-progress");
    expect(value.failures).toEqual([]);
    value.dispose();
  });

  it("does not merge into an absent or changed-tab projection", async () => {
    const capacity = deferred<QueryResult>();
    const value = fixture(() => capacity.promise);
    const run = value.refreshChrome();
    value.setTab(4);
    capacity.resolve({ PaneChrome: chrome("/wrong-tab", 10) });
    await run;

    expect(value.state.chrome()).toBeNull();
    expect(value.state.window()).toBeNull();
    expect(value.state.held()).toBeNull();
    expect(value.state.draft()).toBe("");
    expect(value.failures).toEqual([]);
    value.dispose();
  });
});
