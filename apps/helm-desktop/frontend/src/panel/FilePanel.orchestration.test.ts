import { describe, expect, it } from "vitest";
import { CoreCommandGateway } from "../coreCommandGateway";
import type { Command, PaneChromeSnapshot, Query, QueryResult, SortKey, WindowResult, WorkspaceSnapshot } from "../generated/api";
import { createFilePanelSortOrchestrator, type PanelProjection } from "./filePanelSortOrchestrator";
import type { LocationStripItem } from "./paneLocations";
import { panelState } from "./panelState";
import { paneSortHeaders } from "./sortHeaders";

const request = { offset: 4, len: 20 };
const workspace = (tab = 3): WorkspaceSnapshot => ({ active_side: "left", left: { side: "left", active_tab: tab, tabs: [] }, right: { side: "right", active_tab: 4, tabs: [] } }) as WorkspaceSnapshot;
const chrome = (key: SortKey): PaneChromeSnapshot => ({ breadcrumbs: [], path: "/fixture", provider_kind: "Virtual", provider_label: "Fixture", sort_key: key, sort_direction: "Asc" });
const windowResult = (names: string[]): WindowResult => ({ complete: true, cursor_index: 0, enumeration_phase: "Complete", generation: 1, listing_error: null, total: names.length, rows: names.map((name) => ({ name, size: 1, modified_unix_ms: 0, is_dir: false, is_symlink: false, is_hidden: false, selected: false })) });

function projectionQuery(state: { key: SortKey; names: string[] }, seen: Query[]) {
  return async (query: Query): Promise<QueryResult> => {
    seen.push(query);
    if (query === "Locations") return { Locations: [] };
    if (query === "Connections") return { Connections: [] };
    return typeof query !== "string" && "PaneChrome" in query ? { PaneChrome: chrome(state.key) } : { Window: windowResult(state.names) };
  };
}

describe("FilePanel production sort orchestrator", () => {
  it("flows Size and Modified through the gateway and publishes exact header plus rows", async () => {
    const state = { key: "Name" as SortKey, names: ["alpha", "zeta"] };
    const seenQueries: Query[] = [];
    const seenCommands: Command[] = [];
    const gateway = new CoreCommandGateway(async (command) => {
      seenCommands.push(command);
      if (typeof command !== "string" && "Execute" in command && command.Execute.id === "view.sort") {
        state.key = command.Execute.args?.key as SortKey;
        state.names = state.key === "Size" ? ["large", "small"] : ["new", "old"];
      }
      return null;
    });
    let published: PanelProjection | undefined;
    const failures: string[] = [];
    const orchestrator = createFilePanelSortOrchestrator({
      queryCore: projectionQuery(state, seenQueries), commandGateway: gateway,
      pane: () => "left", tab: () => 3, refreshWorkspace: async () => workspace(),
      publish: (projection) => { published = projection; }, failLocations: () => undefined, fail: (message) => failures.push(message),
    });

    await orchestrator.activate("Size", request);
    expect(paneSortHeaders(published!.chrome).find((header) => header.pressed)?.key).toBe("Size");
    expect(published!.window.rows.map((row) => row.name)).toEqual(["large", "small"]);
    await orchestrator.activate("Mtime", request);
    expect(paneSortHeaders(published!.chrome).find((header) => header.pressed)?.key).toBe("Mtime");
    expect(published!.window.rows.map((row) => row.name)).toEqual(["new", "old"]);
    expect(seenCommands.filter((command) => typeof command !== "string" && "Execute" in command && command.Execute.id === "view.sort")).toEqual([
      { Execute: { id: "view.sort", args: { key: "Size" } } },
      { Execute: { id: "view.sort", args: { key: "Mtime" } } },
    ]);
    expect(seenQueries).toEqual([
      { PaneChrome: { tab: 3 } }, { ListWindow: { tab: 3, offset: 4, len: 20 } },
      { PaneChrome: { tab: 3 } }, { ListWindow: { tab: 3, offset: 4, len: 20 } },
    ]);
    expect(failures).toEqual([]);
  });

  it("rejects an older sequence and a projection for a changed tab", async () => {
    let currentTab = 3;
    const batches: Array<{ resolveChrome: (value: QueryResult) => void; resolveWindow: (value: QueryResult) => void }> = [];
    let batch = -1;
    const queryCore = (query: Query): Promise<QueryResult> => {
      if (query === "Locations") return Promise.resolve({ Locations: [] });
      if (query === "Connections") return Promise.resolve({ Connections: [] });
      if (typeof query !== "string" && "PaneChrome" in query) {
        batch += 1;
        let resolveChrome!: (value: QueryResult) => void;
        let resolveWindow: (value: QueryResult) => void = () => undefined;
        const chromePromise = new Promise<QueryResult>((resolve) => { resolveChrome = resolve; });
        batches.push({ resolveChrome, resolveWindow });
        return chromePromise;
      }
      return new Promise<QueryResult>((resolve) => { batches[batch]!.resolveWindow = resolve; });
    };
    const publications: PanelProjection[] = [];
    const orchestrator = createFilePanelSortOrchestrator({
      queryCore, commandGateway: new CoreCommandGateway(async () => null), pane: () => "left",
      tab: () => currentTab, refreshWorkspace: async () => workspace(currentTab),
      publish: (projection) => publications.push(projection), failLocations: () => undefined, fail: () => undefined,
    });
    const first = orchestrator.fetch(request);
    const second = orchestrator.fetch(request);
    batches[1]!.resolveChrome({ PaneChrome: chrome("Size") });
    batches[1]!.resolveWindow({ Window: windowResult(["newest"]) });
    await second;
    batches[0]!.resolveChrome({ PaneChrome: chrome("Name") });
    batches[0]!.resolveWindow({ Window: windowResult(["stale"]) });
    await first;
    expect(publications.map((item) => item.window.rows[0]?.name)).toEqual(["newest"]);

    const changedTab = orchestrator.fetch(request);
    currentTab = 9;
    batches[2]!.resolveChrome({ PaneChrome: chrome("Mtime") });
    batches[2]!.resolveWindow({ Window: windowResult(["wrong-tab"]) });
    await changedTab;
    expect(publications.map((item) => item.window.rows[0]?.name)).toEqual(["newest"]);

    let rejectChangedTab!: (error: Error) => void;
    const pendingFailure = new Promise<QueryResult>((_resolve, reject) => { rejectChangedTab = reject; });
    const staleFailures: string[] = [];
    const rejecting = createFilePanelSortOrchestrator({
      queryCore: () => pendingFailure,
      commandGateway: new CoreCommandGateway(async () => null), pane: () => "left", tab: () => currentTab,
      refreshWorkspace: async () => workspace(currentTab), publish: () => undefined,
      failLocations: () => undefined, fail: (message) => staleFailures.push(message),
    });
    const staleError = rejecting.fetch(request);
    currentTab = 10;
    rejectChangedTab(new Error("wrong-tab failure"));
    await staleError;
    expect(staleFailures).toEqual([]);
  });

  it("surfaces query and gateway failures", async () => {
    const failures: string[] = [];
    const queryFailure = createFilePanelSortOrchestrator({
      queryCore: async () => { throw new Error("projection failed"); },
      commandGateway: new CoreCommandGateway(async () => null), pane: () => "left", tab: () => 3,
      refreshWorkspace: async () => workspace(), publish: () => undefined, failLocations: () => undefined, fail: (message) => failures.push(message),
    });
    await queryFailure.fetch(request);
    const gatewayFailure = createFilePanelSortOrchestrator({
      queryCore: async () => ({ PaneChrome: chrome("Name") }),
      commandGateway: new CoreCommandGateway(async () => { throw new Error("gateway failed"); }), pane: () => "left", tab: () => 3,
      refreshWorkspace: async () => workspace(), publish: () => undefined, failLocations: () => undefined, fail: (message) => failures.push(message),
    });
    await gatewayFailure.activate("Size", request);
    expect(failures).toEqual(["projection failed", "gateway failed"]);
  });
  it("echoes typed breadcrumb targets and dispatches open/connect without secrets before exact refetch", async () => {
    const exactTarget = "sftp://me@box.test:22/a/%2F/b";
    const commands: Command[] = [];
    const queries: Query[] = [];
    const gateway = new CoreCommandGateway(async (command) => { commands.push(command); return null; });
    const queryCore = projectionQuery({ key: "Name", names: ["fresh"] }, queries);
    const publications: PanelProjection[] = [];
    const orchestrator = createFilePanelSortOrchestrator({ queryCore, commandGateway: gateway, pane: () => "right", tab: () => 4,
      refreshWorkspace: async () => ({ ...workspace(3), active_side: "right" } as WorkspaceSnapshot),
      publish: (projection) => publications.push(projection), failLocations: () => undefined, fail: () => undefined });
    await orchestrator.navigate(exactTarget, request);
    await orchestrator.activateLocation({ locationId: "local-id", label: "Disk", availability: "Available", availabilityCopy: "Available", action: "open", actionCopy: "Open", locationIdForOpen: "local-id" }, request);
    await orchestrator.activateLocation({ locationId: "remote-id", label: "Box", availability: "Unknown", availabilityCopy: "Availability unknown", action: "connect", actionCopy: "Disconnected — Connect", nickname: "Box" }, request);
    expect(commands).toEqual([
      { Execute: { id: "tab.activate", args: { tab: 4 } } }, { Navigate: { path: exactTarget } },
      { Execute: { id: "tab.activate", args: { tab: 4 } } }, { Execute: { id: "locations.open", args: { id: "local-id", pane: "right" } } },
      { Execute: { id: "tab.activate", args: { tab: 4 } } }, { Execute: { id: "connections.connect", args: { nickname: "Box", pane: "right" } } },
    ]);
    expect(JSON.stringify(commands)).not.toContain("password");
    expect(queries).toEqual([
      { PaneChrome: { tab: 4 } }, { ListWindow: { tab: 4, offset: 4, len: 20 } },
      { PaneChrome: { tab: 4 } }, { ListWindow: { tab: 4, offset: 4, len: 20 } }, "Locations", "Connections",
      { PaneChrome: { tab: 4 } }, { ListWindow: { tab: 4, offset: 4, len: 20 } }, "Locations", "Connections",
    ]);
    expect(publications).toHaveLength(3);
  });

  it("keeps registry failures independent through healthy streaming and later windows until registry recovery", async () => {
    let registryMode: "failure" | "mismatch" | "success" = "failure";
    const listingFailures: string[] = [];
    const registryFailures: string[] = [];
    let registryFailure: string | null = null;
    const registryPublications: LocationStripItem[][] = [];
    const publications: PanelProjection[] = [];
    const queryCore = async (value: Query): Promise<QueryResult> => {
      if (value === "Locations") {
        return registryMode === "mismatch" ? { Connections: [] } : { Locations: [] };
      }
      if (value === "Connections") {
        if (registryMode === "failure") throw new Error("credential store unavailable");
        return { Connections: [] };
      }
      if (typeof value !== "string" && "PaneChrome" in value) return { PaneChrome: chrome("Name") };
      return { Window: { ...windowResult(["healthy row"]), complete: false, enumeration_phase: "Streaming" } };
    };
    const orchestrator = createFilePanelSortOrchestrator({
      queryCore, commandGateway: new CoreCommandGateway(async () => null), pane: () => "left", tab: () => 3,
      chrome: () => chrome("Name"), refreshWorkspace: async () => workspace(),
      publish: (projection) => publications.push(projection),
      publishLocations: (items) => { registryPublications.push(items); registryFailure = null; },
      fail: (message) => listingFailures.push(message),
      failLocations: (message) => { registryFailures.push(message); registryFailure = message; },
    });

    await orchestrator.initial(request);
    expect(publications.at(-1)?.window.rows[0]?.name).toBe("healthy row");
    expect(publications.at(-1)?.window.complete).toBe(false);
    expect(listingFailures).toEqual([]);
    expect(registryFailures).toEqual(["credential store unavailable"]);
    expect(registryFailure).toBe("credential store unavailable");
    expect(panelState(listingFailures.at(-1) ?? null, publications.at(-1)!.window).kind).toBe("streaming");
    await orchestrator.fetchWindow({ offset: 20, len: 20 });
    expect(publications.at(-1)?.window.rows[0]?.name).toBe("healthy row");
    expect(publications.at(-1)?.window.complete).toBe(false);
    expect(registryFailures).toEqual(["credential store unavailable"]);
    expect(registryPublications).toEqual([]);
    expect(registryFailure).toBe("credential store unavailable");
    expect(panelState(listingFailures.at(-1) ?? null, publications.at(-1)!.window).kind).toBe("streaming");
    const listingBeforeRetries = publications.at(-1)!;

    registryMode = "mismatch";
    await orchestrator.refreshLocations();
    expect(listingFailures).toEqual([]);
    expect(registryFailures.at(-1)).toBe("expected a Locations result, got Connections");
    expect(registryFailure).toBe("expected a Locations result, got Connections");
    expect(publications.at(-1)).toBe(listingBeforeRetries);
    expect(panelState(listingFailures.at(-1) ?? null, publications.at(-1)!.window).kind).toBe("streaming");

    registryMode = "success";
    await orchestrator.fetchWindow({ offset: 40, len: 20 });
    expect(registryFailures).toHaveLength(2);
    const listingBeforeSuccessRetry = publications.at(-1)!;
    await orchestrator.refreshLocations();
    expect(registryPublications).toEqual([[]]);
    expect(registryFailure).toBeNull();
    expect(publications.at(-1)).toBe(listingBeforeSuccessRetry);
    expect(panelState(listingFailures.at(-1) ?? null, publications.at(-1)!.window).kind).toBe("streaming");
  });

  it("uses exactly one ListWindow query for every repeated production window fetch", async () => {
    const queries: Query[] = [];
    const currentChrome = chrome("Name");
    const queryCore = async (value: Query): Promise<QueryResult> => {
      queries.push(value);
      if (value === "Connections") throw new Error("connection store unavailable");
      if (typeof value !== "string" && "ListWindow" in value) return { Window: windowResult(["row"]) };
      throw new Error("hot path issued a non-window query");
    };
    const failures: string[] = [];
    const orchestrator = createFilePanelSortOrchestrator({
      queryCore, commandGateway: new CoreCommandGateway(async () => null), pane: () => "left", tab: () => 3,
      chrome: () => currentChrome, refreshWorkspace: async () => workspace(), publish: () => undefined,
      failLocations: () => undefined, fail: (message) => failures.push(message),
    });
    await orchestrator.fetchWindow({ offset: 0, len: 20 });
    await orchestrator.fetchWindow({ offset: 20, len: 20 });
    await orchestrator.fetchWindow({ offset: 40, len: 20 });
    expect(queries).toEqual([
      { ListWindow: { tab: 3, offset: 0, len: 20 } },
      { ListWindow: { tab: 3, offset: 20, len: 20 } },
      { ListWindow: { tab: 3, offset: 40, len: 20 } },
    ]);
    expect(failures).toEqual([]);
  });

});
